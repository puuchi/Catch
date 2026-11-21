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
fn generation2_context_uses_last_actual_progress_and_scoped_drafts_including_explicit_empty() {
    let mut original = fixture();
    let mut activities = json(&original, "activity-log.json");
    let rows = activities["activities"].as_array_mut().unwrap();
    let a = rows
        .iter_mut()
        .find(|matter| matter["id"] == "matter-a")
        .unwrap();
    a["sessions"].as_array_mut().unwrap().last_mut().unwrap()["progress"] = "".into();
    let b = rows
        .iter_mut()
        .find(|matter| matter["id"] == "matter-b")
        .unwrap();
    b["currentWork"] = "".into();
    original.insert(
        "activity-log.json".into(),
        serde_json::to_vec(&activities).unwrap(),
    );
    let mut ui = json(&original, "catch-ui-state.json");
    ui["currentWorkDrafts"] =
        serde_json::json!({"matter-d":"Draft D", "unrelated":"Must not leak"});
    ui["progressDrafts"]["foreign:0"] = "Foreign draft".into();
    original.insert(
        "catch-ui-state.json".into(),
        serde_json::to_vec(&ui).unwrap(),
    );
    let before = original.clone();
    let legacy = profile::prepare(original.clone(), context()).unwrap();
    let upgraded = profile::prepare_generation2(original.clone(), context()).unwrap();
    assert_eq!(original, before);
    let upgraded_activity = json(&upgraded, "activity-log.json");
    let context_for = |id: &str| {
        upgraded_activity["activities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|matter| matter["id"] == id)
            .unwrap()["currentWork"]
            .clone()
    };
    assert_eq!(context_for("matter-a"), "");
    assert_eq!(context_for("matter-b"), "");
    assert_eq!(context_for("matter-d"), "Draft D");
    assert_eq!(
        context_for("matter-running"),
        "Synthetic unsaved working draft"
    );
    for old in json(&legacy, "activity-log.json")["activities"]
        .as_array()
        .unwrap()
    {
        let new = upgraded_activity["activities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|matter| matter["id"] == old["id"])
            .unwrap();
        assert_eq!(old["sessions"], new["sessions"]);
        assert_eq!(old["segments"], new["segments"]);
    }
    assert_eq!(
        json(&upgraded, "catch-ui-state.json")["currentWorkDrafts"]["matter-running"],
        "Synthetic unsaved working draft"
    );
    assert!(json(&upgraded, "catch-ui-state.json")["progressDrafts"]
        .get("matter-running:0")
        .is_none());
    assert_eq!(
        json(&upgraded, "catch-ui-state.json")["progressDrafts"]["foreign:0"],
        "Foreign draft"
    );
    assert_eq!(
        profile::prepare_generation2(upgraded.clone(), context()).unwrap(),
        upgraded
    );
}

#[test]
fn generation2_context_drafts_clear_without_crossing_matters_and_old_drafts_never_replay() {
    let mut files = fixture();
    let mut ui = json(&files, "catch-ui-state.json");
    ui["currentWorkDrafts"] = serde_json::json!({"matter-running":""});
    files.insert(
        "catch-ui-state.json".into(),
        serde_json::to_vec(&ui).unwrap(),
    );
    let mut upgraded = profile::prepare_generation2(files, context()).unwrap();
    let mut activity = json(&upgraded, "activity-log.json");
    let running = activity["activities"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|matter| matter["id"] == "matter-running")
        .unwrap();
    assert_eq!(running["currentWork"], "");
    running["currentWork"] = "Saved after upgrade".into();
    upgraded.insert(
        "activity-log.json".into(),
        serde_json::to_vec(&activity).unwrap(),
    );
    let reopened = profile::prepare_generation2(upgraded.clone(), context()).unwrap();
    assert_eq!(reopened, upgraded);
    for invalid in [
        serde_json::json!(false),
        serde_json::json!("x".repeat(2001)),
    ] {
        let mut files = fixture();
        let mut ui = json(&files, "catch-ui-state.json");
        ui["currentWorkDrafts"] = serde_json::json!({"matter-running":invalid});
        files.insert(
            "catch-ui-state.json".into(),
            serde_json::to_vec(&ui).unwrap(),
        );
        let before = files.clone();
        assert!(profile::prepare_generation2(files.clone(), context()).is_err());
        assert_eq!(files, before);
    }
}

#[test]
fn generation2_empty_profile_materializes_every_barrier_and_is_repeatable() {
    let prepared = profile::prepare_generation2(Default::default(), context()).unwrap();
    assert_eq!(json(&prepared, "activity-log.json")["version"], 3);
    assert_eq!(json(&prepared, "catch-growth.json")["version"], 2);
    assert_eq!(json(&prepared, "catch-finish-receipts.json")["version"], 3);
    assert_eq!(
        json(&prepared, "catch-profile-format.json"),
        serde_json::json!({"version":1,"minWriterGeneration":2})
    );
    assert!(profile::preflight(&prepared).is_err());
    assert_eq!(
        profile::prepare_generation2(prepared.clone(), context()).unwrap(),
        prepared
    );
}

#[test]
fn generation2_upgrade_preserves_recovered_v3_data_and_original_bytes() {
    let original = fixture();
    let legacy = profile::prepare(original.clone(), context()).unwrap();
    let upgraded = profile::prepare_generation2(original.clone(), context()).unwrap();
    assert_eq!(original, fixture());
    for (name, bytes) in &legacy {
        match name.as_str() {
            "catch-profile-format.json" => continue,
            "activity-log.json" | "catch-growth.json" | "catch-finish-receipts.json" => {
                let mut old = json(&legacy, name);
                let mut new = json(&upgraded, name);
                old.as_object_mut().unwrap().remove("version");
                new.as_object_mut().unwrap().remove("version");
                if name == "activity-log.json" {
                    assert_eq!(new["resourceLinksVersion"], 1);
                    new.as_object_mut().unwrap().remove("resourceLinksVersion");
                    let todos: catch_core::todos::Document = serde_json::from_value(serde_json::json!({
                        "todos": json(&legacy, "todos.json"), "archive": json(&legacy, "archive.json"), "revision":0
                    })).unwrap();
                    for (previous, updated) in old["activities"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .zip(new["activities"].as_array().unwrap())
                    {
                        let previous: tracking::Matter =
                            serde_json::from_value(previous.clone()).unwrap();
                        let updated: tracking::Matter =
                            serde_json::from_value(updated.clone()).unwrap();
                        let before = catch_core::resources::effective(&previous, &todos)
                            .into_iter()
                            .map(|row| row.resource)
                            .collect::<Vec<_>>();
                        let after = catch_core::resources::effective(&updated, &todos)
                            .into_iter()
                            .map(|row| row.resource)
                            .collect::<Vec<_>>();
                        assert_eq!(before, after);
                    }
                    for matter in old["activities"].as_array_mut().unwrap() {
                        matter.as_object_mut().unwrap().remove("resources");
                    }
                    for matter in new["activities"].as_array_mut().unwrap() {
                        matter.as_object_mut().unwrap().remove("currentWork");
                        matter.as_object_mut().unwrap().remove("resources");
                    }
                    for entry in new["trash"].as_array_mut().unwrap() {
                        entry["activity"]
                            .as_object_mut()
                            .unwrap()
                            .remove("currentWork");
                    }
                }
                assert_eq!(old, new, "{name}");
            }
            "catch-ui-state.json" => {
                let mut updated = json(&upgraded, name);
                assert_eq!(
                    updated["currentWorkDrafts"]["matter-running"],
                    "Synthetic unsaved working draft"
                );
                updated.as_object_mut().unwrap().remove("currentWorkDrafts");
                let mut old = json(&legacy, name);
                old["progressDrafts"]
                    .as_object_mut()
                    .unwrap()
                    .remove("matter-running:0");
                assert_eq!(old, updated);
            }
            _ => assert_eq!(bytes, &upgraded[name], "{name}"),
        }
    }
    assert!(profile::preflight(&upgraded).is_err());
    assert_eq!(
        profile::prepare_generation2(upgraded.clone(), context()).unwrap(),
        upgraded
    );
}

#[test]
fn generation2_incomplete_or_mismatched_barriers_are_rejected() {
    let complete = profile::prepare_generation2(fixture(), context()).unwrap();
    for name in [
        "activity-log.json",
        "catch-growth.json",
        "catch-finish-receipts.json",
        "catch-profile-format.json",
    ] {
        let mut missing = complete.clone();
        missing.remove(name);
        assert!(
            profile::preflight_generation2(&missing).is_err(),
            "missing {name}"
        );
        let mut mismatch = complete.clone();
        let mut value = json(&mismatch, name);
        let field = if name == "catch-profile-format.json" {
            "minWriterGeneration"
        } else {
            "version"
        };
        value[field] = 1.into();
        mismatch.insert(name.into(), serde_json::to_vec(&value).unwrap());
        assert!(
            profile::preflight_generation2(&mismatch).is_err(),
            "mismatch {name}"
        );
    }
}

#[test]
fn generation_one_rejects_generation_two_sidecars_and_precise_deadlines() {
    for name in ["catch-companion.json", "catch-reminders.json"] {
        let mut files = fixture();
        files.insert(name.into(), br#"{"version":1}"#.to_vec());
        assert!(profile::preflight(&files).is_err());
        for invalid in [br#"{"version":2}"#.as_slice(), b"broken".as_slice()] {
            files.insert(name.into(), invalid.to_vec());
            assert!(profile::preflight_generation2(&files).is_err());
        }
    }
    for name in ["todos.json", "archive.json"] {
        let mut files = fixture();
        let mut todos = json(&files, name);
        todos[0]["deadline"] = "2026-11-21T10:30:00+08:00".into();
        files.insert(name.into(), serde_json::to_vec(&todos).unwrap());
        assert!(profile::preflight(&files).is_err());
        assert!(profile::preflight_generation2(&files).is_ok());
    }
    let mut files = fixture();
    let mut rules = json(&files, "catch-recurrences.json");
    rules["templates"][0]["fields"]["deadline"] = "2026-11-21T10:30:00+08:00".into();
    files.insert("catch-recurrences.json".into(), serde_json::to_vec(&rules).unwrap());
    assert!(profile::preflight(&files).is_err());
    assert!(profile::preflight_generation2(&files).is_ok());
    let mut files = fixture();
    files.insert(
        "catch-finish-pending.json".into(),
        br#"{"version":3,"resourcesTransaction":{"version":1,"changes":[]}}"#.to_vec(),
    );
    assert!(profile::preflight_generation2(&files).is_err());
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
