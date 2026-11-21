use catch_app::{profile, Context};
use catch_core::tracking::{self, Status};
use serde_json::Value;

fn fixture() -> profile::Files {
    macro_rules! files {
        ($($name:literal),+ $(,)?) => {
            [$(($name.into(), include_bytes!(concat!("fixtures/v3-profile/profile/", $name)).to_vec())),+].into()
        };
    }
    files![
        "activity-log.json",
        "activity-log.json.bak",
        "archive.json",
        "catch-finish-receipts.json",
        "catch-growth.json",
        "catch-growth.json.bak",
        "catch-preferences.json",
        "catch-recurrences.json",
        "catch-ui-state.json",
        "synthetic-extra.txt",
        "todos.json",
        "todos.json.bak",
    ]
}
fn context() -> Context<'static> {
    Context {
        now: tracking::timestamp("2026-11-20T10:00:00Z").unwrap(),
        local_day: "2026-11-20",
        new_id: "upgrade-v3-fixed",
    }
}
fn json(files: &profile::Files, name: &str) -> Value {
    serde_json::from_slice(&files[name]).unwrap()
}

#[test]
fn released_v3_sample_preserves_ids_history_resources_todos_growth_settings_and_drafts() {
    let original = fixture();
    let before = original.clone();
    let prepared = profile::prepare(original.clone(), context()).unwrap();
    assert_eq!(
        original, before,
        "candidate preparation must not alter original bytes"
    );
    assert_eq!(fixture(), before);
    let expected = json(&original, "activity-log.json");
    let actual = json(&prepared, "activity-log.json");
    assert_eq!(actual["activities"].as_array().unwrap().len(), 4);
    assert_eq!(actual["trash"], expected["trash"]);
    for (old, new) in expected["activities"]
        .as_array()
        .unwrap()
        .iter()
        .zip(actual["activities"].as_array().unwrap())
    {
        assert_eq!(new["id"], old["id"]);
        assert_eq!(new["name"], old["name"]);
        assert_eq!(new["todoId"], old["todoId"]);
        assert_eq!(new["resources"], old["resources"]);
        assert_eq!(
            new["sessions"].as_array().unwrap().len(),
            old["sessions"].as_array().unwrap().len()
        );
        for (old_session, new_session) in old["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .zip(new["sessions"].as_array().unwrap())
        {
            assert_eq!(new_session["id"], old_session["id"]);
            assert_eq!(new_session["progress"], old_session["progress"]);
        }
        if old["status"] != "running" {
            assert_eq!(new, old);
        }
    }
    for name in [
        "todos.json",
        "archive.json",
        "catch-recurrences.json",
        "catch-growth.json",
        "catch-finish-receipts.json",
        "catch-ui-state.json",
        "catch-preferences.json",
    ] {
        assert_eq!(
            json(&prepared, name),
            json(&original, name),
            "changed {name}"
        );
    }
    let todos = json(&prepared, "todos.json");
    assert_eq!(todos.as_array().unwrap().len(), 4);
    assert!(todos
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["id"] == "todo-open" && t["done"] == true));
    assert!(todos
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["id"] == "todo-trash" && t["deletedAt"].is_string()));
    assert_eq!(json(&prepared, "archive.json")[0]["id"], "todo-archive");
    assert_eq!(
        json(&prepared, "catch-growth.json")["days"]["2026-11-20"]["plant"],
        "tulip"
    );
    assert!(json(&prepared, "catch-growth.json")["days"]["2026-11-20"]["celebratedAt"].is_string());
    assert_eq!(
        json(&prepared, "catch-ui-state.json")["progressDrafts"]["matter-running:0"],
        "Synthetic unsaved working draft"
    );
    assert_eq!(
        prepared["synthetic-extra.txt"],
        original["synthetic-extra.txt"]
    );
    assert_eq!(
        json(&prepared, "catch-profile-format.json"),
        serde_json::json!({"version":1,"minWriterGeneration":1})
    );
}

#[test]
fn released_v3_running_work_stops_at_checkpoint_without_offline_time_or_new_sessions() {
    let original = fixture();
    let prepared = profile::prepare(original, context()).unwrap();
    let tracking: tracking::Document =
        serde_json::from_slice(&prepared["activity-log.json"]).unwrap();
    let mut total = 0;
    for (id, minutes, sessions) in [
        ("matter-a", 27, 3),
        ("matter-b", 7, 1),
        ("matter-d", 20, 1),
        ("matter-running", 5, 1),
    ] {
        let matter = tracking.activities.iter().find(|m| m.id == id).unwrap();
        assert_eq!(
            matter.duration(context().now, None).unwrap(),
            minutes * 60_000,
            "{id}"
        );
        assert_eq!(matter.sessions.as_ref().unwrap().len(), sessions);
        total += matter.duration(context().now, None).unwrap();
    }
    assert_eq!(total, 59 * 60_000);
    let running = tracking
        .activities
        .iter()
        .find(|m| m.id == "matter-running")
        .unwrap();
    assert_eq!(running.status, Status::Paused);
    assert_eq!(running.pause_reason.as_deref(), Some("interrupted"));
    assert_eq!(
        running.sessions.as_ref().unwrap()[0].end_time.as_deref(),
        Some("2026-11-20T01:05:00.000Z")
    );
    assert_eq!(tracking.trash.len(), 1);
    assert_eq!(
        tracking.trash[0]
            .activity
            .duration(context().now, None)
            .unwrap(),
        3 * 60_000
    );
    let second = profile::prepare(prepared.clone(), context()).unwrap();
    assert_eq!(
        second, prepared,
        "second preparation must not change candidate bytes"
    );
}
