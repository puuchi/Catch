use catch_core::{
    resources::{self, Kind, Owner, Resource},
    todos, tracking,
};

fn data() -> (tracking::Document, todos::Document) {
    let records = todos::Document::default()
        .apply(
            &todos::Command::Create(todos::Fields {
                text: "Synthetic shared source".into(),
                notes: String::new(),
                urgent: false,
                deadline: None,
            }),
            0,
            todos::Context {
                now: 0,
                local_day: "1970-01-01",
                new_id: "todo",
            },
        )
        .unwrap();
    let mut activity = tracking::Document::default()
        .apply(
            &tracking::Command::Start {
                name: "Synthetic matter".into(),
                todo_id: Some("todo".into()),
                resources: vec![],
            },
            0,
            tracking::Context {
                now: 0,
                new_id: "matter",
            },
        )
        .unwrap();
    activity.version = 3;
    (activity, records)
}
fn resource(id: &str, target: &str) -> Resource {
    Resource::new(id, Kind::Web, target, Some(id)).unwrap()
}

#[test]
fn exact_legacy_copies_collapse_once_but_differences_and_later_local_refs_remain() {
    let (mut activity, mut records) = data();
    let shared = resource("shared", "https://example.com/shared");
    let mut difference = resource("difference", "https://example.com/difference");
    records.todos[0].resources = vec![shared.clone(), difference.clone()];
    difference.title = "Intentional local label".into();
    activity.activities[0].resources = vec![shared.clone(), difference.clone()];
    let migrated = resources::migrate_links(&activity, &records).unwrap();
    assert_eq!(migrated.activities[0].resources, vec![difference.clone()]);
    assert_eq!(activity.activities[0].resources.len(), 2);
    let effective = resources::effective(&migrated.activities[0], &records);
    assert_eq!(effective.len(), 2);
    assert_eq!(
        effective[0].owner,
        Owner::Matter {
            id: "matter".into()
        }
    );
    assert_eq!(effective[1].owner, Owner::Todo { id: "todo".into() });
    records.todos[0].resources.clear();
    assert_eq!(
        resources::effective(&migrated.activities[0], &records).len(),
        1
    );
    let mut later = migrated;
    later.activities[0].resources.push(shared);
    assert_eq!(resources::migrate_links(&later, &records).unwrap(), later);
}

#[test]
fn archived_source_and_normalized_targets_preserve_real_owner_then_detach_independently() {
    let (mut activity, mut records) = data();
    records.todos[0].resources = vec![
        resource("same-id", "https://example.com/shared"),
        resource("second", "https://example.com/second"),
    ];
    records.archive = std::mem::take(&mut records.todos);
    activity.activities[0].resources = vec![resource("same-id", "https://example.com/local")];
    let effective = resources::effective(&activity.activities[0], &records);
    assert_eq!(effective.len(), 3);
    assert_eq!(effective[1].owner, Owner::Todo { id: "todo".into() });
    resources::detach(&mut activity.activities[0], &records).unwrap();
    assert_eq!(activity.activities[0].todo_id, None);
    assert_eq!(activity.activities[0].resources.len(), 3);
    resources::validate_list(&activity.activities[0].resources).unwrap();
    records.archive[0].resources.clear();
    assert_eq!(
        resources::effective(&activity.activities[0], &records).len(),
        3
    );
    let mut same_target = activity.activities[0].clone();
    same_target.todo_id = Some("todo".into());
    same_target.resources =
        vec![Resource::new("local", Kind::File, "c:/Synthetic/Brief.docx", None).unwrap()];
    records.archive[0].resources =
        vec![Resource::new("shared", Kind::File, "C:\\Synthetic\\BRIEF.docx", None).unwrap()];
    let effective = resources::effective(&same_target, &records);
    assert_eq!(effective.len(), 1);
    assert_eq!(
        effective[0].owner,
        Owner::Matter {
            id: "matter".into()
        }
    );
}

#[test]
fn generation2_start_never_copies_shared_references_from_command_payload() {
    let document = tracking::Document {
        version: 3,
        ..Default::default()
    };
    let next = document
        .apply(
            &tracking::Command::Start {
                name: "Shared work".into(),
                todo_id: Some("todo".into()),
                resources: vec![resource("shared", "https://example.com/shared")],
            },
            0,
            tracking::Context {
                now: 0,
                new_id: "matter",
            },
        )
        .unwrap();
    assert!(next.activities[0].resources.is_empty());
}

#[test]
fn detach_retains_all_64_references_and_allows_maintenance_but_no_more_attachments() {
    let (mut activity, mut records) = data();
    activity.activities[0].resources = (0..32)
        .map(|index| {
            resource(
                &format!("local-{index}"),
                &format!("https://example.com/local/{index}"),
            )
        })
        .collect();
    records.todos[0].resources = (0..32)
        .map(|index| {
            resource(
                &format!("shared-{index}"),
                &format!("https://example.com/shared/{index}"),
            )
        })
        .collect();
    resources::detach(&mut activity.activities[0], &records).unwrap();
    assert_eq!(activity.activities[0].resources.len(), 64);
    assert!(activity.activities[0].todo_id.is_none());
    activity.validate().unwrap();
    let owner = Owner::Matter {
        id: "matter".into(),
    };
    let relocated = resources::Command::Relocate {
        owner: owner.clone(),
        resource_id: "local-0".into(),
        target: "https://example.com/moved".into(),
        title: None,
    }
    .apply(&activity.activities[0].resources, "unused")
    .unwrap();
    assert_eq!(relocated.len(), 64);
    assert!(resources::Command::AttachLocal {
        owner: owner.clone(),
        kind: Kind::Web,
        target: "https://example.com/new".into(),
        title: None
    }
    .apply(&relocated, "new")
    .is_err());
    let removed = resources::Command::Remove {
        owner,
        resource_id: "shared-0".into(),
    }
    .apply(&relocated, "unused")
    .unwrap();
    assert_eq!(removed.len(), 63);
    assert!(
        resources::validate_list(&removed).is_err(),
        "Todo and newly supplied lists remain capped at32"
    );
}
