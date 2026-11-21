//! Startup recovery runs against a detached copy before any profile file changes.
use crate::{view_session::Session, Context, Service};
use catch_storage::Disk;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

pub type Files = BTreeMap<String, Vec<u8>>;
#[derive(Default)]
struct Candidate(Mutex<Files>);
impl Disk for Candidate {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self
            .0
            .lock()
            .map_err(|_| "候选数据锁失败")?
            .get(name)
            .cloned())
    }
    fn write_atomic(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        self.0
            .lock()
            .map_err(|_| "候选数据锁失败")?
            .insert(name.into(), bytes.into());
        Ok(())
    }
    fn remove(&self, name: &str) -> Result<(), String> {
        self.0.lock().map_err(|_| "候选数据锁失败")?.remove(name);
        Ok(())
    }
}

pub fn preflight(files: &Files) -> Result<(), String> {
    preflight_for(files, 1)
}

/// Generation 2 remains a separate opt-in until the host installs the guarded
/// profile transaction; the generation 1 checkpoint must keep rejecting it.
pub fn preflight_generation2(files: &Files) -> Result<(), String> {
    preflight_recovery_sources(files)?;
    preflight_for(files, 2)?;
    let version = |name: &str| -> Option<u64> {
        files
            .get(name)
            .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
            .and_then(|value| value["version"].as_u64())
    };
    let marker = files
        .get("catch-profile-format.json")
        .map(|bytes| serde_json::from_slice::<Value>(bytes))
        .transpose()
        .map_err(|e| e.to_string())?;
    let generation2 = marker
        .as_ref()
        .is_some_and(|value| value["minWriterGeneration"].as_u64() == Some(2));
    let advanced = version("activity-log.json") == Some(3)
        || version("catch-growth.json") == Some(2)
        || version("catch-finish-receipts.json") == Some(3);
    if (generation2 || advanced)
        && (!generation2
            || version("activity-log.json") != Some(3)
            || version("catch-growth.json") != Some(2)
            || version("catch-finish-receipts.json") != Some(3))
    {
        return Err("第二代数据兼容屏障不完整，请先恢复完整备份".into());
    }
    Ok(())
}

/// This gate is safe during a guarded mixed-file replacement: validate present
/// sidecars without requiring every generation barrier or primary to exist yet.
pub fn preflight_recovery_sources(files: &Files) -> Result<(), String> {
    let replacing_profile = files
        .get("catch-finish-pending.json")
        .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
        .is_some_and(|guard| {
            guard["version"].as_u64() == Some(3)
                && guard["profileTransaction"]["version"].as_u64() == Some(2)
                && guard["profileTransaction"]["id"].is_string()
                && matches!(
                    guard["profileTransaction"]["direction"].as_str(),
                    Some("forward" | "rollback")
                )
                && guard["profileTransaction"]["before"].is_array()
                && guard["profileTransaction"]["after"].is_array()
        });
    for name in ["catch-companion.json", "catch-companion.json.bak"] {
        if let Some(bytes) = files.get(name) {
            crate::companion_data::validate_raw(bytes)
                .map_err(|error| format!("{name}：{error}"))?;
        }
    }
    for name in ["catch-reminders.json", "catch-reminders.json.bak"] {
        if let Some(bytes) = files.get(name) {
            crate::reminders::validate_file(bytes).map_err(|error| format!("{name}：{error}"))?;
        }
    }
    for name in ["catch-companion.json", "catch-reminders.json"] {
        if !files.contains_key(name)
            && files.contains_key(&format!("{name}.bak"))
            && !replacing_profile
        {
            return Err(format!("{name} 主文件缺失但备份存在，已停止恢复写入"));
        }
    }
    Ok(())
}

fn preflight_for(files: &Files, generation: u64) -> Result<(), String> {
    let mut pending = 0;
    for (name, bytes) in files {
        let resource_pending = name == "catch-finish-pending.json"
            && generation == 2
            && catch_storage::resources::is_pending(bytes)?;
        let versions: &[u64] = match name.as_str() {
            "catch-companion.json" | "catch-reminders.json" if generation < 2 => {
                return Err(format!("{name} 需要第二代数据格式，请使用兼容版本"));
            }
            "catch-companion.json" | "catch-reminders.json" => &[1],
            "activity-log.json" if generation == 2 => &[1, 2, 3],
            "activity-log.json" => &[1, 2],
            "catch-finish-receipts.json" if generation == 2 => &[2, 3],
            "catch-finish-receipts.json" => &[2],
            "catch-growth.json" if generation == 2 => &[1, 2],
            "catch-finish-pending.json" if resource_pending => &[3],
            "catch-finish-pending.json" => &[1, 2],
            "catch-growth.json"
            | "catch-recurrences.json"
            | "catch-ui-state.json"
            | "catch-archive-pending.json"
            | "catch-schedule-pending.json"
            | "catch-import-pending.json"
            | "catch-profile-format.json" => &[1],
            "todos.json" | "archive.json" | "catch-preferences.json" => &[],
            _ => continue,
        };
        let value: Value = serde_json::from_slice(bytes)
            .map_err(|error| format!("{name} 无法读取，原件已保留：{error}"))?;
        if name == "catch-reminders.json" {
            crate::reminders::validate_file(bytes)?;
        }
        if name == "catch-companion.json" {
            crate::companion_data::validate_raw(bytes)?;
        }
        if generation < 2
            && matches!(name.as_str(), "todos.json" | "archive.json")
            && value.as_array().is_some_and(|rows| {
                rows.iter()
                    .any(|row| row["deadline"].as_str().is_some_and(|date| date.len() > 10))
            })
        {
            return Err(format!("{name} 包含精确截止时间，需要第二代兼容版本"));
        }
        if generation < 2
            && name == "catch-recurrences.json"
            && value["templates"].as_array().is_some_and(|rows| {
                rows.iter().any(|row| {
                    row["fields"]["deadline"]
                        .as_str()
                        .is_some_and(|date| date.len() > 10)
                })
            })
        {
            return Err("重复待办包含精确截止时间，需要第二代兼容版本".into());
        }
        if name.ends_with("-pending.json") {
            pending += 1;
        }
        let old_receipts = name == "catch-finish-receipts.json" && value.is_array();
        if !versions.is_empty()
            && !old_receipts
            && !value["version"]
                .as_u64()
                .is_some_and(|v| versions.contains(&v))
        {
            return Err(format!("{name} 版本不受支持，已停止写入，请使用兼容版本"));
        }
        if name == "activity-log.json"
            && value
                .get("sessionVersion")
                .is_some_and(|v| v.as_u64() != Some(1))
        {
            return Err("投入数据版本不受支持，已停止写入".into());
        }
        if name == "catch-profile-format.json"
            && !value["minWriterGeneration"]
                .as_u64()
                .is_some_and(|value| (1..=generation).contains(&value))
        {
            return Err("数据需要较新版本，已停止写入".into());
        }
    }
    if pending > 1 {
        return Err("存在多份未完成事务，已停止写入，请保留目录".into());
    }
    for name in [
        "todos.json",
        "archive.json",
        "activity-log.json",
        "catch-recurrences.json",
        "catch-growth.json",
        "catch-ui-state.json",
        "catch-preferences.json",
        "catch-finish-receipts.json",
        "catch-companion.json",
        "catch-reminders.json",
    ] {
        if !files.contains_key(name) && files.contains_key(&format!("{name}.bak")) {
            return Err(format!("{name} 主文件缺失但备份存在，已停止写入"));
        }
    }
    Ok(())
}

pub fn prepare_generation2(files: Files, context: Context<'_>) -> Result<Files, String> {
    preflight_generation2(&files)?;
    let disk = Arc::new(Candidate(Mutex::new(files)));
    let service = Service::open(disk.clone(), context).map_err(|error| error.message)?;
    if service.snapshot().storage_blocked {
        return Err("候选数据恢复尚未完成，原件已保留".into());
    }
    Session::open(disk.clone())?;
    let snapshot = service.snapshot();
    let mut files = disk.0.lock().map_err(|_| "候选数据锁失败")?.clone();
    migrate_current_work(&mut files, &snapshot.tracking)?;
    for (name, version, fallback) in [
        (
            "activity-log.json",
            3,
            serde_json::to_value(snapshot.tracking).map_err(|e| e.to_string())?,
        ),
        (
            "catch-growth.json",
            2,
            serde_json::to_value(snapshot.growth).map_err(|e| e.to_string())?,
        ),
        (
            "catch-finish-receipts.json",
            3,
            serde_json::json!({"version":3,"receipts":[]}),
        ),
    ] {
        let mut value: Value = files
            .get(name)
            .map(|bytes| serde_json::from_slice(bytes))
            .transpose()
            .map_err(|e| format!("{name} 无法读取：{e}"))?
            .unwrap_or(fallback);
        if !files.contains_key(name) || value["version"].as_u64() != Some(version) {
            value["version"] = version.into();
            files.insert(
                name.into(),
                serde_json::to_vec(&value).map_err(|e| e.to_string())?,
            );
        }
    }
    let tracking = files.get("activity-log.json").ok_or("缺少活动候选")?;
    let document = serde_json::from_slice(tracking).map_err(|error| error.to_string())?;
    let migrated = catch_core::resources::migrate_links(&document, &snapshot.todos)?;
    if migrated != document {
        files.insert(
            "activity-log.json".into(),
            serde_json::to_vec(&migrated).map_err(|error| error.to_string())?,
        );
    }
    files.insert(
        "catch-profile-format.json".into(),
        br#"{"version":1,"minWriterGeneration":2}"#.to_vec(),
    );
    preflight_generation2(&files)?;
    // Domain loading checks that every new barrier is writable without being
    // downgraded; all writes still happen against a detached map.
    let check = Arc::new(Candidate(Mutex::new(files.clone())));
    Service::open(check, context).map_err(|error| error.message)?;
    Ok(files)
}

fn migrate_current_work(
    files: &mut Files,
    tracking: &catch_core::tracking::Document,
) -> Result<(), String> {
    let mut document = tracking.clone();
    let activating = document.version < 3;
    let mut ui: Value = files
        .get("catch-ui-state.json")
        .map(|bytes| serde_json::from_slice(bytes))
        .transpose()
        .map_err(|error| format!("界面草稿无法读取：{error}"))?
        .unwrap_or_else(|| serde_json::json!({"version":1}));
    if ui
        .get("currentWorkDrafts")
        .is_some_and(|value| !value.is_object())
    {
        return Err("当前工作草稿格式无效，原件已保留".into());
    }
    let mut drafts = ui
        .get("currentWorkDrafts")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut legacy = ui
        .get("progressDrafts")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut ui_changed = false;
    let mut consumed = vec![];
    for matter in &mut document.activities {
        let last = matter
            .sessions
            .as_ref()
            .and_then(|sessions| sessions.last());
        if let Some(session) = last.filter(|session| legacy.contains_key(&session.id)) {
            consumed.push(session.id.clone());
        }
        // A residual session draft must never replay over a later saved context.
        if !activating && matter.current_work.is_some() {
            continue;
        }
        let legacy_draft = last.and_then(|session| legacy.get(&session.id));
        let draft = drafts.get(&matter.id).or(legacy_draft);
        let current = match draft {
            Some(value) => Some(
                value
                    .as_str()
                    .ok_or("当前工作草稿须为文字，原件已保留")?
                    .to_owned(),
            ),
            None => None,
        };
        if let Some(value) = &current {
            if !drafts.contains_key(&matter.id) {
                drafts.insert(matter.id.clone(), value.clone().into());
                ui_changed = true;
            }
        }
        matter.current_work = Some(
            current
                .or_else(|| matter.current_work.clone())
                .unwrap_or_else(|| {
                    last.map(|session| session.progress.clone())
                        .unwrap_or_default()
                }),
        );
    }
    for entry in &mut document.trash {
        if !activating && entry.activity.current_work.is_some() {
            continue;
        }
        let last = entry
            .activity
            .sessions
            .as_ref()
            .and_then(|sessions| sessions.last())
            .or(entry.session.as_ref());
        if entry.activity.current_work.is_none() {
            entry.activity.current_work = Some(
                last.map(|session| session.progress.clone())
                    .unwrap_or_default(),
            );
        }
    }
    document.validate()?;
    for id in consumed {
        legacy.remove(&id);
        ui_changed = true;
    }
    if document != *tracking {
        files.insert(
            "activity-log.json".into(),
            serde_json::to_vec(&document).map_err(|error| error.to_string())?,
        );
    }
    if ui_changed {
        ui["currentWorkDrafts"] = drafts.into();
        ui["progressDrafts"] = legacy.into();
        files.insert(
            "catch-ui-state.json".into(),
            serde_json::to_vec(&ui).map_err(|error| error.to_string())?,
        );
    }
    Ok(())
}

pub fn prepare(files: Files, context: Context<'_>) -> Result<Files, String> {
    preflight(&files)?;
    let disk = Arc::new(Candidate(Mutex::new(files)));
    let service = Service::open(disk.clone(), context).map_err(|error| error.message)?;
    if service.snapshot().storage_blocked {
        return Err("候选数据恢复尚未完成，原件已保留".into());
    }
    Session::open(disk.clone())?;
    let mut files = disk.0.lock().map_err(|_| "候选数据锁失败")?.clone();
    files.insert(
        "catch-profile-format.json".into(),
        br#"{"version":1,"minWriterGeneration":1}"#.to_vec(),
    );
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn context() -> Context<'static> {
        Context {
            now: 1_700_000_000_000,
            local_day: "2023-11-14",
            new_id: "startup-test",
        }
    }
    #[test]
    fn rejected_files_and_future_versions_never_return_a_candidate() {
        for (name, body) in [
            ("todos.json", "broken"),
            ("activity-log.json", r#"{"version":99}"#),
            (
                "catch-profile-format.json",
                r#"{"version":1,"minWriterGeneration":2}"#,
            ),
            ("catch-ui-state.json", r#"{"version":2}"#),
            ("catch-finish-pending.json", r#"{"version":99}"#),
        ] {
            let files = [(name.into(), body.as_bytes().to_vec())].into();
            assert!(prepare(files, context()).is_err(), "{name}");
        }
    }
    #[test]
    fn missing_primary_and_conflicting_transactions_are_blocked() {
        let files = [("catch-preferences.json.bak".into(), b"{}".to_vec())].into();
        assert!(preflight(&files).is_err());
        let files = ["catch-archive-pending.json", "catch-schedule-pending.json"]
            .into_iter()
            .map(|name| (name.into(), br#"{"version":1}"#.to_vec()))
            .collect();
        assert!(preflight(&files).is_err());
    }
    #[test]
    fn recovery_gate_checks_present_backups_but_defers_guarded_missing_primary_and_mixed_barriers()
    {
        let companion = serde_json::to_vec(&crate::companion_data::Document::default()).unwrap();
        let reminders = serde_json::to_vec(&crate::reminders::Document::default()).unwrap();
        let mut files: Files = [
            ("catch-companion.json.bak".into(), companion.clone()),
            ("catch-reminders.json.bak".into(), reminders),
        ]
        .into();
        assert!(preflight_recovery_sources(&files).is_err());
        // The storage recovery still fully verifies this descriptor and its staged
        // snapshots; this early gate must permit a legitimate replacement gap.
        files.insert("catch-finish-pending.json".into(), br#"{"version":3,"profileTransaction":{"version":2,"id":"guarded","direction":"forward","before":[],"after":[]}}"#.to_vec());
        files.insert("activity-log.json".into(), br#"{"version":2}"#.to_vec());
        files.insert("catch-growth.json".into(), br#"{"version":2}"#.to_vec());
        preflight_recovery_sources(&files).unwrap();
        files.insert("catch-companion.json.bak".into(), b"broken".to_vec());
        assert!(preflight_recovery_sources(&files).is_err());
        files.insert("catch-companion.json.bak".into(), companion);
        files.insert(
            "catch-reminders.json.bak".into(),
            br#"{"version":99}"#.to_vec(),
        );
        assert!(preflight_recovery_sources(&files).is_err());
    }
    #[test]
    fn detached_startup_keeps_unknown_originals_and_is_repeatable() {
        let files = [("private-extra.txt".into(), b"synthetic".to_vec())].into();
        let first = prepare(files, context()).unwrap();
        assert_eq!(first["private-extra.txt"], b"synthetic");
        let second = prepare(first.clone(), context()).unwrap();
        assert_eq!(first, second);
    }
}
