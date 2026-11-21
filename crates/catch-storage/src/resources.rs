//! Reference-preserving cross-file changes use the earliest old-reader barrier.
use crate::{encode, Disk, Result, TodosStore, TrackingStore};
use catch_core::{recurrence, todos, tracking};
use serde::{Deserialize, Serialize};

const PENDING: &str = "catch-finish-pending.json";
const FILES: [&str; 4] = [
    "activity-log.json",
    "todos.json",
    "archive.json",
    "catch-recurrences.json",
];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    file: String,
    before: Option<String>,
    after: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Transaction {
    version: u32,
    changes: Vec<Change>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Guard {
    version: u32,
    resources_transaction: Transaction,
}

fn validate(guard: &Guard) -> Result<()> {
    let transaction = &guard.resources_transaction;
    let with_note = transaction.version == 2;
    if guard.version != 3
        || !matches!(transaction.version, 1 | 2)
        || transaction.changes.len() != FILES.len() + usize::from(with_note)
        || (with_note
            && transaction
                .changes
                .iter()
                .filter(|change| change.file == catch_core::companion::FILE)
                .count()
                != 1)
        || FILES.iter().any(|file| {
            transaction
                .changes
                .iter()
                .filter(|change| change.file == *file)
                .count()
                != 1
        })
    {
        return Err("资料事务版本或文件集合无效".into());
    }
    for after in [false, true] {
        let raw = |file: &str| {
            let change = transaction
                .changes
                .iter()
                .find(|change| change.file == file)
                .unwrap();
            if after {
                Some(change.after.as_bytes())
            } else {
                change.before.as_deref().map(str::as_bytes)
            }
        };
        if let Some(bytes) = raw(FILES[0]) {
            let document = crate::tracking::decode_import(bytes)?;
            if document.version != 3 {
                return Err("资料事务需要第二代活动格式".into());
            }
        } else {
            return Err("资料事务缺少活动原件".into());
        }
        let read_todos = |name| -> Result<Vec<todos::Todo>> {
            raw(name)
                .map(serde_json::from_slice)
                .transpose()
                .map_err(|e| format!("资料事务待办无法读取：{e}"))
                .map(Option::unwrap_or_default)
        };
        let document = todos::Document {
            todos: read_todos(FILES[1])?,
            archive: read_todos(FILES[2])?,
            revision: 0,
        };
        todos::validate_records(&document.todos)?;
        todos::validate_records(&document.archive)?;
        let rules: recurrence::Document = raw(FILES[3])
            .map(serde_json::from_slice)
            .transpose()
            .map_err(|e| format!("资料事务周期无法读取：{e}"))?
            .unwrap_or_default();
        rules.validate_links(&document)?;
        if with_note {
            let bytes = raw(catch_core::companion::FILE).ok_or("转待办事务缺少收集记录原件")?;
            let companion: catch_core::companion::Document = serde_json::from_slice(bytes)
                .map_err(|error| format!("转待办事务收集记录无效：{error}"))?;
            companion.validate()?;
        }
    }
    Ok(())
}

fn validate_barriers(disk: &dyn Disk) -> Result<()> {
    for (name, field, expected) in [
        ("catch-profile-format.json", "minWriterGeneration", 2),
        ("catch-growth.json", "version", 2),
        ("catch-finish-receipts.json", "version", 3),
    ] {
        let value: serde_json::Value =
            serde_json::from_slice(&disk.read(name)?.ok_or("资料事务缺少第二代屏障")?)
                .map_err(|e| e.to_string())?;
        if value[field].as_u64() != Some(expected)
            || (name == "catch-profile-format.json" && value["version"].as_u64() != Some(1))
        {
            return Err("资料事务兼容屏障不完整".into());
        }
    }
    Ok(())
}

/// False identifies other pending protocols; recognized malformed data is an error.
pub fn is_pending(bytes: &[u8]) -> Result<bool> {
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| format!("结束恢复日志无法读取：{e}"))?;
    if value.get("resourcesTransaction").is_none() {
        return Ok(false);
    }
    let guard: Guard =
        serde_json::from_value(value).map_err(|e| format!("资料恢复日志无效：{e}"))?;
    validate(&guard)?;
    Ok(true)
}

pub fn recover(disk: &dyn Disk) -> Result<bool> {
    let Some(bytes) = disk.read(PENDING)? else {
        return Ok(false);
    };
    if !is_pending(&bytes)? {
        return Ok(false);
    }
    validate_barriers(disk)?;
    for name in [
        "catch-import-pending.json",
        "catch-archive-pending.json",
        "catch-schedule-pending.json",
        "catch-restore-pending.json",
    ] {
        if disk.read(name)?.is_some() {
            return Err("资料恢复存在其他未完成事务，已停止写入".into());
        }
    }
    let guard: Guard = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    // Validate every preimage before the first replacement, including unchanged files.
    for change in &guard.resources_transaction.changes {
        let actual = disk.read(&change.file)?;
        if actual.as_deref() != change.before.as_deref().map(str::as_bytes)
            && actual.as_deref() != Some(change.after.as_bytes())
        {
            return Err("资料事务期间文件被外部修改，已停止恢复并保留原件".into());
        }
    }
    for change in &guard.resources_transaction.changes {
        if disk.read(PENDING)?.as_deref() != Some(&bytes) {
            return Err("资料事务守卫被外部修改".into());
        }
        let actual = disk.read(&change.file)?;
        if actual.as_deref() == Some(change.after.as_bytes()) {
            continue;
        }
        if actual.as_deref() != change.before.as_deref().map(str::as_bytes) {
            return Err("资料写入前文件已变化".into());
        }
        if let Some(before) = &change.before {
            disk.write_atomic(&format!("{}.bak", change.file), before.as_bytes())?;
        }
        disk.write_atomic(&change.file, change.after.as_bytes())?;
    }
    for change in &guard.resources_transaction.changes {
        if disk.read(&change.file)?.as_deref() != Some(change.after.as_bytes()) {
            return Err("资料提交后校验失败".into());
        }
    }
    if disk.read(PENDING)?.as_deref() != Some(&bytes) {
        return Err("资料事务守卫在提交前变化".into());
    }
    validate_barriers(disk)?;
    disk.remove(PENDING)?;
    Ok(true)
}

pub fn commit(
    tracking: &mut TrackingStore,
    todos: &mut TodosStore,
    activity: tracking::Document,
    records: todos::Document,
    rules: recurrence::Document,
) -> Result<()> {
    commit_inner(tracking, todos, activity, records, rules, None)
}

pub struct NoteUpdate {
    pub before: Vec<u8>,
    pub after: catch_core::companion::Document,
}
pub fn commit_note(
    tracking: &mut TrackingStore,
    todos: &mut TodosStore,
    activity: tracking::Document,
    records: todos::Document,
    rules: recurrence::Document,
    note: NoteUpdate,
) -> Result<()> {
    commit_inner(tracking, todos, activity, records, rules, Some(note))
}

fn commit_inner(
    tracking: &mut TrackingStore,
    todos: &mut TodosStore,
    activity: tracking::Document,
    records: todos::Document,
    rules: recurrence::Document,
    note: Option<NoteUpdate>,
) -> Result<()> {
    if tracking.blocked || todos.blocked {
        return Err("存储需要恢复，已停止资料操作".into());
    }
    if !std::sync::Arc::ptr_eq(&tracking.disk, &todos.disk) {
        return Err("资料事务必须使用同一存储".into());
    }
    activity.validate()?;
    todos::validate_records(&records.todos)?;
    todos::validate_records(&records.archive)?;
    rules.validate_links(&records)?;
    todos.check_external()?;
    let disk = tracking.disk.clone();
    for name in ["catch-import-pending.json", "catch-restore-pending.json"] {
        if disk.read(name)?.is_some() {
            return Err("资料操作发现其他未完成事务".into());
        }
    }
    if disk.read(PENDING)?.is_some() || disk.read(FILES[0])? != tracking.expected {
        return Err("发现未完成事务或活动文件外部修改".into());
    }
    validate_barriers(disk.as_ref())?;
    if let Some(note) = &note {
        if disk.read(catch_core::companion::FILE)?.as_ref() != Some(&note.before) {
            return Err("收集记录已被修改，已停止转待办".into());
        }
        note.after.validate()?;
    }
    let after = [
        encode(&activity)?,
        encode(&records.todos)?,
        encode(&records.archive)?,
        encode(&rules)?,
    ];
    let before = [
        tracking.expected.clone(),
        todos.expected.clone(),
        todos.expected_archive.clone(),
        todos.expected_rules.clone(),
    ];
    let mut changes = FILES
        .iter()
        .zip(before)
        .zip(&after)
        .map(|((name, before), after)| {
            Ok(Change {
                file: (*name).into(),
                before: before
                    .map(String::from_utf8)
                    .transpose()
                    .map_err(|_| "资料原件不是UTF-8")?,
                after: String::from_utf8(after.clone()).map_err(|_| "资料候选不是UTF-8")?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let with_note = note.is_some();
    if let Some(note) = note {
        changes.push(Change {
            file: catch_core::companion::FILE.into(),
            before: Some(String::from_utf8(note.before).map_err(|_| "收集记录原件不是UTF-8")?),
            after: String::from_utf8(encode(&note.after)?).map_err(|_| "收集记录候选不是UTF-8")?,
        });
    }
    let guard = Guard {
        version: 3,
        resources_transaction: Transaction {
            version: if with_note { 2 } else { 1 },
            changes,
        },
    };
    validate(&guard)?;
    tracking.blocked = true;
    todos.blocked = true;
    disk.write_atomic(PENDING, &encode(&guard)?)?;
    recover(disk.as_ref())?;
    tracking.state = activity;
    tracking.expected = Some(after[0].clone());
    todos.state = records;
    todos.expected = Some(after[1].clone());
    todos.expected_archive = Some(after[2].clone());
    todos.rules = rules;
    todos.expected_rules = Some(after[3].clone());
    tracking.blocked = false;
    todos.blocked = false;
    Ok(())
}
