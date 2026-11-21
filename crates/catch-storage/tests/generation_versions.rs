use catch_core::{growth, tracking};
use catch_storage::{Disk, FileDisk, GrowthStore, TrackingStore};
use std::sync::Arc;

#[test]
fn generation_two_activity_survives_migration_commands_and_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let disk = Arc::new(FileDisk::new(directory.path()).unwrap());
    let document = tracking::Document {
        version: 3,
        ..Default::default()
    };
    disk.write_atomic("activity-log.json", &serde_json::to_vec(&document).unwrap())
        .unwrap();
    let mut store = TrackingStore::open(disk.clone(), 0, "generation-test").unwrap();
    assert_eq!(store.snapshot().migrated().unwrap().version, 3);
    store
        .command(
            &tracking::Command::Start {
                name: "Synthetic activity".into(),
                todo_id: None,
                resources: vec![],
            },
            0,
            tracking::Context {
                now: 0,
                new_id: "matter-a",
            },
        )
        .unwrap();
    store
        .command(
            &tracking::Command::Pause {
                reason: "manual".into(),
                cutoff: None,
            },
            store.snapshot().revision,
            tracking::Context {
                now: 1000,
                new_id: "unused",
            },
        )
        .unwrap();
    let reopened = TrackingStore::open(disk.clone(), 2000, "generation-reopen").unwrap();
    assert_eq!(reopened.snapshot().version, 3);
    assert_eq!(reopened.snapshot().activities.len(), 1);
    let saved: serde_json::Value =
        serde_json::from_slice(&disk.read("activity-log.json").unwrap().unwrap()).unwrap();
    assert_eq!(saved["version"], 3);
}

#[test]
fn generation_two_growth_preserves_version_across_commands_and_observation() {
    let directory = tempfile::tempdir().unwrap();
    let disk = Arc::new(FileDisk::new(directory.path()).unwrap());
    let document = growth::Document {
        version: 2,
        ..Default::default()
    };
    disk.write_atomic("catch-growth.json", &serde_json::to_vec(&document).unwrap())
        .unwrap();
    let context = growth::Context {
        now: 0,
        local_day: "1970-01-01",
    };
    let mut store = GrowthStore::open(disk.clone()).unwrap();
    store
        .command(&growth::Command::SetGoal { minutes: Some(1) }, 0, context)
        .unwrap();
    store
        .command(
            &growth::Command::Choose {
                plant: growth::Plant::Tulip,
            },
            1,
            context,
        )
        .unwrap();
    store.observe(context, 60_000).unwrap();
    let reopened = GrowthStore::open(disk.clone()).unwrap();
    assert_eq!(reopened.snapshot().version, 2);
    assert!(reopened.snapshot().days["1970-01-01"]
        .celebrated_at
        .is_some());
    let saved: serde_json::Value =
        serde_json::from_slice(&disk.read("catch-growth.json").unwrap().unwrap()).unwrap();
    assert_eq!(saved["version"], 2);
}

#[test]
fn unknown_activity_and_growth_versions_preserve_original_and_backup() {
    for (file, backup, version) in [
        ("activity-log.json", "activity-log.json.bak", 4),
        ("catch-growth.json", "catch-growth.json.bak", 3),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let disk = Arc::new(FileDisk::new(directory.path()).unwrap());
        let mut value = if file == "activity-log.json" {
            serde_json::to_value(tracking::Document::default()).unwrap()
        } else {
            serde_json::to_value(growth::Document::default()).unwrap()
        };
        value["version"] = version.into();
        let original = serde_json::to_vec(&value).unwrap();
        disk.write_atomic(file, &original).unwrap();
        disk.write_atomic(backup, b"preserved backup").unwrap();
        if file == "activity-log.json" {
            assert!(TrackingStore::open(disk.clone(), 0, "future").is_err());
        } else {
            assert!(GrowthStore::open(disk.clone()).is_err());
        }
        assert_eq!(disk.read(file).unwrap().unwrap(), original);
        assert_eq!(disk.read(backup).unwrap().unwrap(), b"preserved backup");
    }
}
