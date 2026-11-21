use catch_app::reminders::{Action, Engine};
use catch_core::todos::Todo;
use catch_storage::{Disk, FileDisk};
use serde_json::json;
use std::sync::{Arc, Mutex};

fn todo(id: &str, deadline: &str) -> Todo {
    serde_json::from_value(json!({"id":id,"text":id,"done":false,"deadline":deadline})).unwrap()
}
fn date(_day: &str, minute: u16) -> Result<i64, String> {
    Ok(i64::from(minute) * 60_000)
}
fn open() -> (tempfile::TempDir, Arc<FileDisk>, Engine) {
    let directory = tempfile::tempdir().unwrap();
    let disk = Arc::new(FileDisk::new(directory.path()).unwrap());
    let engine = Engine::open(disk.clone()).unwrap();
    (directory, disk, engine)
}

#[test]
fn date_only_uses_configured_time_exact_deadlines_use_their_timezone_and_restart_does_not_repeat() {
    let (_directory, disk, mut engine) = open();
    let todos = [
        todo("date", "1970-01-01"),
        todo("exact", "1970-01-01T09:30:00+08:00"),
    ];
    assert_eq!(engine.date_minute(), 540);
    assert!(engine.poll(&todos, 5_399_999, date).unwrap().is_empty());
    let due = engine.poll(&todos, 5_400_000, date).unwrap();
    assert_eq!(
        due.iter()
            .map(|row| row.todo_id.as_str())
            .collect::<Vec<_>>(),
        ["exact"]
    );
    engine.set_date_minute(600).unwrap();
    assert!(engine.poll(&todos, 35_999_999, date).unwrap().is_empty());
    assert_eq!(
        engine.poll(&todos, 36_000_000, date).unwrap()[0].todo_id,
        "date"
    );
    let mut reopened = Engine::open(disk).unwrap();
    assert_eq!(reopened.date_minute(), 600);
    assert!(reopened.poll(&todos, 90_000_000, date).unwrap().is_empty());
    assert_eq!(reopened.pending(&todos).len(), 2);
}

#[test]
fn sleep_coalesces_due_items_and_snooze_is_durable_with_only_supported_durations() {
    let (_directory, disk, mut engine) = open();
    let todos = [
        todo("a", "1970-01-01T00:00:01Z"),
        todo("b", "1970-01-01T00:00:02Z"),
    ];
    let due = engine.poll(&todos, 60_000, date).unwrap();
    assert_eq!(due.len(), 2);
    assert!(engine.poll(&todos, 60_001, date).unwrap().is_empty());
    assert!(engine
        .action(
            &todos,
            "a",
            &todos[0].deadline.clone().unwrap(),
            Action::Snooze(5),
            60_000
        )
        .is_err());
    engine
        .action(
            &todos,
            "a",
            todos[0].deadline.as_deref().unwrap(),
            Action::Snooze(10),
            60_000,
        )
        .unwrap();
    let mut reopened = Engine::open(disk).unwrap();
    assert_eq!(reopened.pending(&todos).len(), 1);
    assert!(reopened.poll(&todos, 659_999, date).unwrap().is_empty());
    assert_eq!(
        reopened.poll(&todos, 660_000, date).unwrap()[0].todo_id,
        "a"
    );
    reopened
        .action(
            &todos,
            "a",
            todos[0].deadline.as_deref().unwrap(),
            Action::Dismiss,
            660_000,
        )
        .unwrap();
    assert_eq!(reopened.pending(&todos).len(), 1);
    assert!(reopened.poll(&todos, 999_999, date).unwrap().is_empty());
}

#[test]
fn completed_deleted_and_changed_deadlines_invalidate_old_actions_and_notifications() {
    let (_directory, _disk, mut engine) = open();
    let mut todos = vec![
        todo("done", "1970-01-01"),
        todo("deleted", "1970-01-01"),
        todo("changed", "1970-01-01"),
    ];
    assert_eq!(engine.poll(&todos, 40_000_000, date).unwrap().len(), 3);
    todos[0].done = true;
    todos[1].deleted_at = Some("1970-01-01T10:00:00Z".into());
    todos[2].deadline = Some("1970-01-02T10:00:00Z".into());
    assert!(engine.pending(&todos).is_empty());
    for id in ["done", "deleted", "changed"] {
        assert!(engine
            .action(&todos, id, "1970-01-01", Action::Snooze(30), 40_000_000)
            .is_err());
    }
    assert!(engine.poll(&todos, 40_000_000, date).unwrap().is_empty());
    assert_eq!(
        engine.poll(&todos, 200_000_000, date).unwrap()[0].todo_id,
        "changed"
    );
}

#[test]
fn notification_failure_is_visible_and_durable_without_triggering_repeated_system_attempts() {
    let (_directory, disk, mut engine) = open();
    let todos = [todo("a", "1970-01-01T00:00:00Z")];
    let due = engine.poll(&todos, 1000, date).unwrap();
    engine
        .delivery(&due, Some("Notifications disabled".into()))
        .unwrap();
    let mut reopened = Engine::open(disk).unwrap();
    assert!(reopened.poll(&todos, 2000, date).unwrap().is_empty());
    let pending = reopened.pending(&todos);
    assert_eq!(
        pending[0].notification_error.as_deref(),
        Some("Notifications disabled")
    );
    assert!(!pending[0].system_confirmed);
}

#[derive(Default)]
struct FaultDisk {
    files: Mutex<std::collections::BTreeMap<String, Vec<u8>>>,
    fail: Mutex<Option<(&'static str, bool)>>,
}
impl Disk for FaultDisk {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.files.lock().unwrap().get(name).cloned())
    }
    fn write_atomic(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let fault = self.fail.lock().unwrap().take();
        if fault == Some((name, false)) {
            return Err("Simulated disk full".into());
        }
        self.files.lock().unwrap().insert(name.into(), bytes.into());
        if fault == Some((name, true)) {
            return Err("Simulated uncertain write".into());
        }
        if fault.is_some_and(|(file, _)| file != name) {
            *self.fail.lock().unwrap() = fault;
        }
        Ok(())
    }
    fn remove(&self, name: &str) -> Result<(), String> {
        self.files.lock().unwrap().remove(name);
        Ok(())
    }
}
#[test]
fn failures_at_each_write_boundary_never_report_delivery_and_reopen_keeps_one_identity() {
    for file in ["catch-reminders.json", "catch-reminders.json.bak"] {
        for after in [false, true] {
            let disk = Arc::new(FaultDisk::default());
            let mut engine = Engine::open(disk.clone()).unwrap();
            engine.set_date_minute(600).unwrap();
            let todos = [todo("a", "1970-01-01T00:00:00Z")];
            *disk.fail.lock().unwrap() = Some((file, after));
            assert!(engine.poll(&todos, 1000, date).is_err());
            let mut reopened = Engine::open(disk).unwrap();
            let first = reopened.poll(&todos, 2000, date).unwrap();
            assert_eq!(
                first.len(),
                usize::from(!(file == "catch-reminders.json" && after))
            );
            assert_eq!(reopened.pending(&todos).len(), 1);
            assert!(reopened.poll(&todos, 3000, date).unwrap().is_empty());
        }
    }
}

#[test]
fn malformed_future_external_and_missing_primary_files_are_never_treated_as_empty() {
    for bytes in [
        b"broken".as_slice(),
        br#"{"version":2,"dateMinute":540,"notices":[]}"#.as_slice(),
        br#"{"version":1,"dateMinute":1440,"notices":[]}"#.as_slice(),
    ] {
        let (_directory, disk, _engine) = open();
        disk.write_atomic("catch-reminders.json", bytes).unwrap();
        assert!(Engine::open(disk.clone()).is_err());
        assert_eq!(disk.read("catch-reminders.json").unwrap().unwrap(), bytes);
    }
    let (_directory, disk, mut engine) = open();
    engine.set_date_minute(600).unwrap();
    disk.write_atomic("catch-reminders.json", b"external edit")
        .unwrap();
    assert!(engine.set_date_minute(601).is_err());
    assert!(engine.is_blocked());
    assert_eq!(
        disk.read("catch-reminders.json").unwrap().unwrap(),
        b"external edit"
    );
    let (_directory, disk, _engine) = open();
    disk.write_atomic("catch-reminders.json.bak", b"backup")
        .unwrap();
    assert!(Engine::open(disk).is_err());
}
