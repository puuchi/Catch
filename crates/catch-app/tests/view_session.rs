use catch_app::view_session::{Phase, Session, UiState};
use catch_storage::{Disk, FileDisk};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
struct Failing {
    inner: FileDisk,
    fail: AtomicBool,
}
#[test]
fn restored_profile_invalidates_old_window_callbacks_and_reloads_saved_state() {
    let dir = tempfile::tempdir().unwrap();
    let disk = Arc::new(FileDisk::new(dir.path()).unwrap());
    let mut session = Session::open(disk.clone()).unwrap();
    let old = session.begin_open().unwrap().unwrap();
    session.painted(old);
    let mut restored = UiState::default();
    restored
        .body
        .insert("activityName".into(), "restored synthetic draft".into());
    disk.write_atomic(
        "catch-ui-state.json",
        &serde_json::to_vec(&restored).unwrap(),
    )
    .unwrap();
    session.reload_after_restore().unwrap();
    assert!(session.ensure(old).is_err());
    let new = session.begin_open().unwrap().unwrap();
    assert!(new > old);
    assert_eq!(
        session.saved().body["activityName"],
        "restored synthetic draft"
    );
    assert!(session.stash(old, UiState::default()).is_err());
}
impl Disk for Failing {
    fn read(&self, key: &str) -> Result<Option<Vec<u8>>, String> {
        self.inner.read(key)
    }
    fn remove(&self, key: &str) -> Result<(), String> {
        self.inner.remove(key)
    }
    fn write_atomic(&self, key: &str, value: &[u8]) -> Result<(), String> {
        if self.fail.load(Ordering::SeqCst) {
            Err("disk full".into())
        } else {
            self.inner.write_atomic(key, value)
        }
    }
}
#[test]
fn collapse_requires_saved_drafts_and_reopening_restores_page_and_unsubmitted_text() {
    let dir = tempfile::tempdir().unwrap();
    let disk = Arc::new(FileDisk::new(dir.path()).unwrap());
    let mut session = Session::open(disk.clone()).unwrap();
    let first = session.begin_open().unwrap().unwrap();
    assert!(session.painted(first));
    let state:UiState=serde_json::from_value(serde_json::json!({"version":1,"page":"current","activityName":"还没提交","editor":{"progress":"编辑到一半"},"scroll":{"current":120}})).unwrap();
    session.prepare_collapse(first, state).unwrap();
    assert_eq!(session.phase(), Phase::Collapsing);
    assert!(session.finish_collapse(first));
    let second = session.begin_open().unwrap().unwrap();
    assert!(second > first);
    assert_eq!(session.saved().body["activityName"], "还没提交");
    assert!(!session.painted(first));
    assert!(!session.failed_open(first));
    assert!(session.painted(second));
    drop(session);
    let restored = Session::open(disk).unwrap();
    assert_eq!(restored.saved().body["editor"]["progress"], "编辑到一半");
}
#[test]
fn failed_draft_save_retains_the_expanded_window_and_prior_disk_state() {
    let dir = tempfile::tempdir().unwrap();
    let disk = Arc::new(Failing {
        inner: FileDisk::new(dir.path()).unwrap(),
        fail: AtomicBool::new(false),
    });
    let mut session = Session::open(disk.clone()).unwrap();
    let generation = session.begin_open().unwrap().unwrap();
    session.painted(generation);
    session.stash(generation, UiState::default()).unwrap();
    let before = disk.read("catch-ui-state.json").unwrap();
    disk.fail.store(true, Ordering::SeqCst);
    let mut state = UiState::default();
    state.body.insert("activityName".into(), "新草稿".into());
    assert!(session.prepare_collapse(generation, state).is_err());
    assert_eq!(session.phase(), Phase::Expanded);
    assert_eq!(disk.read("catch-ui-state.json").unwrap(), before);
}
#[test]
fn timed_out_windows_cannot_hide_or_overwrite_a_new_generation() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::open(Arc::new(FileDisk::new(dir.path()).unwrap())).unwrap();
    let stale = session.begin_open().unwrap().unwrap();
    assert!(session.failed_open(stale));
    let current = session.begin_open().unwrap().unwrap();
    assert!(!session.painted(stale));
    assert!(session.stash(stale, UiState::default()).is_err());
    assert!(session.painted(current));
    assert!(!session.failed_open(stale));
    assert!(!session.finish_collapse(stale));
    assert_eq!(session.phase(), Phase::Expanded);
}

#[test]
fn refreshing_the_current_window_can_report_painted_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::open(Arc::new(FileDisk::new(dir.path()).unwrap())).unwrap();
    let generation = session.begin_open().unwrap().unwrap();
    assert!(session.painted(generation));
    assert!(session.painted(generation));
    assert_eq!(session.phase(), Phase::Expanded);
    session
        .prepare_collapse(generation, UiState::default())
        .unwrap();
    assert!(!session.painted(generation));
    assert!(session.finish_collapse(generation));
    assert!(!session.painted(generation));
}

#[test]
fn invalid_repeat_text_is_a_durable_ui_draft_not_an_active_schedule() {
    for mode in ["composer", "convert", "template"] {
        let dir = tempfile::tempdir().unwrap();
        let disk = Arc::new(FileDisk::new(dir.path()).unwrap());
        let mut session = Session::open(disk.clone()).unwrap();
        let generation = session.begin_open().unwrap().unwrap();
        assert!(session.painted(generation));
        let draft = serde_json::json!({
            "mode": mode,
            "schedule": {"kind": "every", "days": 2},
            "rawNumber": "-1.5",
            "startsOn": "2026-11-20"
        });
        let state = serde_json::from_value(serde_json::json!({
            "version": 1,
            "repeatDraft": draft,
            "composerSchedule": null
        }))
        .unwrap();
        session.prepare_collapse(generation, state).unwrap();
        assert!(session.finish_collapse(generation));
        drop(session);
        let restored = Session::open(disk).unwrap();
        assert_eq!(restored.saved().body["repeatDraft"], draft);
        assert!(restored.saved().body["composerSchedule"].is_null());
        assert!(!dir.path().join("catch-recurrences.json").exists());
    }
}
