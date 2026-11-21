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

fn preflight_for(files: &Files, generation: u64) -> Result<(), String> {
    let mut pending = 0;
    for (name, bytes) in files {
        let versions: &[u64] = match name.as_str() {
            "activity-log.json" if generation == 2 => &[1, 2, 3],
            "activity-log.json" => &[1, 2],
            "catch-finish-receipts.json" if generation == 2 => &[2, 3],
            "catch-finish-receipts.json" => &[2],
            "catch-growth.json" if generation == 2 => &[1, 2],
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
    fn detached_startup_keeps_unknown_originals_and_is_repeatable() {
        let files = [("private-extra.txt".into(), b"synthetic".to_vec())].into();
        let first = prepare(files, context()).unwrap();
        assert_eq!(first["private-extra.txt"], b"synthetic");
        let second = prepare(first.clone(), context()).unwrap();
        assert_eq!(first, second);
    }
}
