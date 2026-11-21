use catch_core::tracking::{Command, Context, Document, Status};
use serde_json::{json, Value};

fn apply(document: &Document, kind: &str, payload: Value, now: i64, id: &str) -> Document {
    let command: Command = serde_json::from_value(json!({"type":kind,"payload":payload})).unwrap();
    document
        .apply(&command, document.revision, Context { now, new_id: id })
        .unwrap()
}
fn start(document: &Document, id: &str, now: i64) -> Document {
    apply(document, "start", json!({"name":id}), now, id)
}
fn current(document: &Document, id: &str) -> Option<String> {
    document
        .activities
        .iter()
        .find(|matter| matter.id == id)
        .unwrap()
        .current_work
        .clone()
}

#[test]
fn current_work_is_independent_from_history_across_switch_pause_recovery_and_resume() {
    let mut document = Document {
        version: 3,
        ..Default::default()
    };
    document = start(&document, "a", 0);
    document = apply(
        &document,
        "set-progress",
        json!({"activityId":"a","sessionId":"a:0","progress":"Historical outcome"}),
        1000,
        "unused",
    );
    let historical = document.activities[0].sessions.as_ref().unwrap()[0]
        .progress
        .clone();
    document = apply(
        &document,
        "set-current-work",
        json!({"activityId":"a","content":"  Work A\nnext action  "}),
        2000,
        "unused",
    );
    document = start(&document, "b", 3000);
    document = apply(
        &document,
        "set-current-work",
        json!({"activityId":"b","content":"Work B"}),
        4000,
        "unused",
    );
    document = document.recover_interrupted(80_000).unwrap();
    assert_eq!(
        current(&document, "a").as_deref(),
        Some("  Work A\nnext action  ")
    );
    assert_eq!(current(&document, "b").as_deref(), Some("Work B"));
    assert_eq!(
        document.activities[0].sessions.as_ref().unwrap()[0].progress,
        historical
    );
    assert_eq!(document.activities[0].duration(80_000, None).unwrap(), 3000);
    assert_eq!(document.activities[1].duration(80_000, None).unwrap(), 1000);
    document = apply(&document, "resume", json!({"id":"a"}), 100_000, "unused");
    assert_eq!(
        document.activities[0]
            .sessions
            .as_ref()
            .unwrap()
            .last()
            .unwrap()
            .progress,
        ""
    );
    assert_eq!(
        document.activities[0].duration(102_000, None).unwrap(),
        5000
    );
    let same = apply(&document, "resume", json!({"id":"a"}), 101_000, "unused");
    assert_eq!(same, document);
    let saved = serde_json::to_vec(&document).unwrap();
    let reopened: Document = serde_json::from_slice(&saved).unwrap();
    assert_eq!(current(&reopened, "a"), current(&document, "a"));
}

#[test]
fn explicit_clear_and_next_session_do_not_recreate_context_or_duplicate_progress() {
    let document = start(
        &Document {
            version: 3,
            ..Default::default()
        },
        "a",
        0,
    );
    let document = apply(
        &document,
        "set-current-work",
        json!({"activityId":"a","content":"Remember me"}),
        1000,
        "unused",
    );
    let document = apply(
        &document,
        "set-current-work",
        json!({"activityId":"a","content":""}),
        2000,
        "unused",
    );
    let document = apply(&document, "pause", json!({}), 3000, "unused");
    let document = apply(&document, "resume", json!({"id":"a"}), 20_000, "unused");
    assert_eq!(current(&document, "a").as_deref(), Some(""));
    let document = apply(
        &document,
        "set-current-work",
        json!({"activityId":"a","content":"Next outcome"}),
        21_000,
        "unused",
    );
    let document = apply(
        &document,
        "next-session",
        json!({"activityId":"a","sessionId":"a:1","progress":"Next outcome"}),
        22_000,
        "unused",
    );
    let matter = &document.activities[0];
    let sessions = matter.sessions.as_ref().unwrap();
    assert_eq!(sessions.len(), 3);
    assert_eq!(
        sessions
            .iter()
            .map(|session| session.progress.as_str())
            .collect::<Vec<_>>(),
        ["", "Next outcome", ""]
    );
    assert_eq!(matter.current_work.as_deref(), Some(""));
    assert_eq!(matter.duration(23_000, None).unwrap(), 6000);
    assert!(document.apply(&serde_json::from_value(json!({"type":"next-session","payload":{"activityId":"a","sessionId":"a:1","progress":"Next outcome"}})).unwrap(), document.revision, Context { now: 23_000, new_id: "unused" }).is_err());
}

#[test]
fn restarting_completed_matter_and_explicit_history_edits_preserve_context() {
    let document = start(
        &Document {
            version: 3,
            ..Default::default()
        },
        "a",
        0,
    );
    let document = apply(
        &document,
        "set-current-work",
        json!({"activityId":"a","content":"Reference context"}),
        1000,
        "unused",
    );
    let document = document
        .finish(
            "a",
            Some("a:0"),
            Some("Final outcome"),
            document.revision,
            Context {
                now: 2000,
                new_id: "unused",
            },
        )
        .unwrap();
    assert_eq!(document.activities[0].status, Status::Completed);
    let document = apply(
        &document,
        "update-matter",
        json!({"id":"a","name":"a","status":"running"}),
        50_000,
        "unused",
    );
    assert_eq!(
        current(&document, "a").as_deref(),
        Some("Reference context")
    );
    assert_eq!(
        document.activities[0].sessions.as_ref().unwrap()[1].progress,
        ""
    );
    let document = apply(
        &document,
        "set-progress",
        json!({"activityId":"a","sessionId":"a:0","progress":"Edited historical outcome"}),
        51_000,
        "unused",
    );
    assert_eq!(
        current(&document, "a").as_deref(),
        Some("Reference context")
    );
    assert_eq!(document.activities[0].duration(51_000, None).unwrap(), 3000);
}

#[test]
fn generation_one_keeps_original_shape_and_rejects_context_commands_without_mutation() {
    let document = start(&Document::default(), "a", 0);
    let before = serde_json::to_vec(&document).unwrap();
    assert!(!String::from_utf8(before.clone())
        .unwrap()
        .contains("currentWork"));
    let command: Command = serde_json::from_value(
        json!({"type":"set-current-work","payload":{"activityId":"a","content":"new"}}),
    )
    .unwrap();
    assert!(document
        .apply(
            &command,
            document.revision,
            Context {
                now: 1000,
                new_id: "unused"
            }
        )
        .is_err());
    assert_eq!(serde_json::to_vec(&document).unwrap(), before);
    let mut upgraded = document.clone();
    upgraded.version = 3;
    let command = Command::SetCurrentWork {
        activity_id: "a".into(),
        content: "x".repeat(2001),
    };
    assert!(upgraded
        .apply(
            &command,
            upgraded.revision,
            Context {
                now: 1000,
                new_id: "unused"
            }
        )
        .is_err());
    let command = Command::SetCurrentWork {
        activity_id: "a".into(),
        content: "ok".into(),
    };
    assert!(upgraded
        .apply(
            &command,
            999,
            Context {
                now: 1000,
                new_id: "unused"
            }
        )
        .is_err());
    assert_eq!(upgraded.activities[0].current_work, None);
}

#[test]
fn restored_matter_and_implicit_resume_keep_context_and_history_without_pause_time() {
    let document = start(
        &Document {
            version: 3,
            ..Default::default()
        },
        "a",
        0,
    );
    let document = apply(
        &document,
        "set-current-work",
        json!({"activityId":"a","content":"Context survives trash"}),
        1000,
        "unused",
    );
    let same = apply(
        &document,
        "set-current-work",
        json!({"activityId":"a","content":"Context survives trash"}),
        2000,
        "unused",
    );
    assert_eq!(same, document);
    let document = apply(&document, "pause", json!({}), 3000, "unused");
    let history = document.activities[0].sessions.clone();
    let document = apply(&document, "remove", json!({"id":"a"}), 4000, "trash-a");
    assert_eq!(
        document.trash[0].activity.current_work.as_deref(),
        Some("Context survives trash")
    );
    let document = apply(
        &document,
        "restore-trash",
        json!({"id":"trash-a"}),
        40_000,
        "unused",
    );
    assert_eq!(document.activities[0].sessions, history);
    let document = apply(&document, "resume", json!({}), 50_000, "unused");
    assert_eq!(
        current(&document, "a").as_deref(),
        Some("Context survives trash")
    );
    assert_eq!(
        document.activities[0].sessions.as_ref().unwrap()[1].progress,
        ""
    );
    assert_eq!(document.activities[0].duration(51_000, None).unwrap(), 4000);
}
