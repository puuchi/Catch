use catch_app::{Context, Request, Service, UserCommand};
use catch_core::{growth::DayBounds, tracking};
use catch_storage::FileDisk;
use serde_json::{json, Value};
use std::{fs, path::PathBuf, sync::Arc};

const DAY: &str = "2026-11-20";
fn fields(text: &str) -> Value {
    json!({"text":text,"notes":"Synthetic compatibility fixture; no personal data","urgent":false,"deadline":"2026-11-22"})
}
fn apply(
    service: &mut Service,
    counter: &mut usize,
    id: &str,
    now: i64,
    group: &str,
    command: Value,
) {
    let snapshot = service.snapshot();
    let revision = match group {
        "todos" => snapshot.todos.revision,
        "growth" => snapshot.growth.revision,
        "recurrence" => snapshot.recurrences.revision,
        "resources" if command["payload"]["owner"]["kind"] == "todo" => snapshot.todos.revision,
        _ => snapshot.tracking.revision,
    };
    let command = match group {
        "recurrence" => json!({"command":command,"expectedTodosRevision":snapshot.todos.revision}),
        "finish" => {
            let mut value = command;
            value["expectedTodosRevision"] = json!(snapshot.todos.revision);
            value
        }
        _ => command,
    };
    let operation: UserCommand =
        serde_json::from_value(json!({"group":group,"command":command})).unwrap();
    *counter += 1;
    service
        .execute(
            Request {
                request_id: format!("v3-fixture-{counter:03}"),
                expected_revision: revision,
                operation,
            },
            Context {
                now,
                local_day: DAY,
                new_id: id,
            },
        )
        .unwrap();
}
fn main() {
    let root = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("explicit temporary profile required"),
    );
    assert!(
        root.ends_with("compat-v3/profile"),
        "use the dedicated synthetic profile"
    );
    assert_eq!(
        fs::read_dir(&root).unwrap().count(),
        0,
        "refuse to overwrite existing profile"
    );
    let base = tracking::timestamp("2026-11-20T00:00:00.000Z").unwrap();
    let disk = Arc::new(FileDisk::new(&root).unwrap());
    let mut service = Service::open(
        disk,
        Context {
            now: base,
            local_day: DAY,
            new_id: "startup-fixed",
        },
    )
    .unwrap();
    let mut counter = 0;
    let mut send = |service: &mut Service, id: &str, minute: i64, group: &str, command: Value| {
        apply(
            service,
            &mut counter,
            id,
            base + minute * 60_000,
            group,
            command,
        )
    };
    send(
        &mut service,
        "todo-archive",
        0,
        "todos",
        json!({"type":"create","payload":fields("Synthetic archived todo")}),
    );
    send(
        &mut service,
        "archived-link",
        0,
        "resources",
        json!({"type":"attach","payload":{"owner":{"kind":"todo","id":"todo-archive"},"kind":"web","target":"https://example.com/archive","title":"Archived reference"}}),
    );
    send(
        &mut service,
        "unused",
        0,
        "todos",
        json!({"type":"complete","payload":{"id":"todo-archive","done":true}}),
    );
    send(
        &mut service,
        "unused",
        0,
        "todos",
        json!({"type":"archive"}),
    );
    send(
        &mut service,
        "todo-completed",
        0,
        "todos",
        json!({"type":"create","payload":fields("Synthetic completed live todo")}),
    );
    send(
        &mut service,
        "unused",
        0,
        "todos",
        json!({"type":"complete","payload":{"id":"todo-completed","done":true}}),
    );
    send(
        &mut service,
        "todo-open",
        0,
        "todos",
        json!({"type":"create","payload":fields("Synthetic linked design review")}),
    );
    for (id, kind, target) in [
        ("res-file", "file", r"C:\CatchSynthetic\brief.docx"),
        ("res-folder", "folder", r"C:\CatchSynthetic\Research"),
        ("res-web", "web", "https://example.com/design"),
    ] {
        send(
            &mut service,
            id,
            0,
            "resources",
            json!({"type":"attach","payload":{"owner":{"kind":"todo","id":"todo-open"},"kind":kind,"target":target,"title":id}}),
        );
    }
    send(
        &mut service,
        "todo-trash",
        0,
        "todos",
        json!({"type":"create","payload":fields("Synthetic recycled todo")}),
    );
    send(
        &mut service,
        "unused",
        0,
        "todos",
        json!({"type":"trash","payload":{"id":"todo-trash"}}),
    );
    send(
        &mut service,
        "template-fixed",
        0,
        "recurrence",
        json!({"type":"create","payload":{"fields":fields("Synthetic repeating checklist"),"resources":[],"schedule":{"kind":"daily"},"startsOn":DAY}}),
    );
    send(
        &mut service,
        "unused",
        0,
        "growth",
        json!({"type":"choose","payload":{"plant":"tulip"}}),
    );
    send(
        &mut service,
        "unused",
        0,
        "growth",
        json!({"type":"set-goal","payload":{"minutes":30}}),
    );
    send(
        &mut service,
        "matter-a",
        1,
        "tracking",
        json!({"type":"start","payload":{"name":"ignored authoritative title","todoId":"todo-open"}}),
    );
    send(
        &mut service,
        "unused",
        11,
        "tracking",
        json!({"type":"next-session","payload":{"activityId":"matter-a","sessionId":"matter-a:0","progress":"Reviewed synthetic requirements"}}),
    );
    send(
        &mut service,
        "unused",
        16,
        "tracking",
        json!({"type":"set-progress","payload":{"activityId":"matter-a","sessionId":"matter-a:1","progress":"Updated synthetic login page"}}),
    );
    send(
        &mut service,
        "unused",
        16,
        "tracking",
        json!({"type":"pause","payload":{}}),
    );
    send(
        &mut service,
        "matter-b",
        20,
        "tracking",
        json!({"type":"start","payload":{"name":"Synthetic independent research"}}),
    );
    send(
        &mut service,
        "matter-resource",
        20,
        "resources",
        json!({"type":"attach","payload":{"owner":{"kind":"matter","id":"matter-b"},"kind":"web","target":"https://example.com/research","title":"Matter-only reference"}}),
    );
    send(
        &mut service,
        "unused",
        27,
        "tracking",
        json!({"type":"set-progress","payload":{"activityId":"matter-b","sessionId":"matter-b:0","progress":"Compared two synthetic options"}}),
    );
    send(
        &mut service,
        "unused",
        27,
        "tracking",
        json!({"type":"end","payload":{"id":"matter-b"}}),
    );
    send(
        &mut service,
        "unused",
        30,
        "tracking",
        json!({"type":"resume","payload":{"id":"matter-a"}}),
    );
    send(
        &mut service,
        "unused",
        42,
        "finish",
        json!({"activityId":"matter-a","sessionId":"matter-a:2","progress":"Completed synthetic review","completeTodo":true}),
    );
    send(
        &mut service,
        "matter-c",
        50,
        "tracking",
        json!({"type":"start","payload":{"name":"Synthetic recycled matter"}}),
    );
    send(
        &mut service,
        "trash-matter-fixed",
        53,
        "tracking",
        json!({"type":"remove","payload":{"id":"matter-c"}}),
    );
    send(
        &mut service,
        "matter-d",
        54,
        "tracking",
        json!({"type":"add-session","payload":{"name":"Synthetic independent research","startTime":"2026-11-19T15:50:00.000Z","endTime":"2026-11-19T16:10:00.000Z","progress":"Synthetic cross-midnight reference (+08:00)"}}),
    );
    send(
        &mut service,
        "matter-running",
        60,
        "tracking",
        json!({"type":"start","payload":{"name":"Synthetic checkpointed work"}}),
    );
    send(
        &mut service,
        "unused",
        60,
        "tracking",
        json!({"type":"set-progress","payload":{"activityId":"matter-running","sessionId":"matter-running:0","progress":"Synthetic saved progress before checkpoint"}}),
    );
    for minute in 61..=65 {
        service.checkpoint(base + minute * 60_000).unwrap();
    }
    let now = base + 65 * 60_000;
    service
        .observe_growth(
            DayBounds {
                day: DAY,
                start: tracking::timestamp("2026-11-19T16:00:00Z").unwrap(),
                end: tracking::timestamp("2026-11-20T16:00:00Z").unwrap(),
            },
            now,
        )
        .unwrap();
    let snapshot = service.snapshot();
    let summary = json!({
        "sourceTag":"v3.0.0","sourceCommit":"333966509bc6edb8a8f17df53a728aa271240395","fixedNow":tracking::iso(now).unwrap(),
        "todoLive":snapshot.todos.todos.len(),"todoArchive":snapshot.todos.archive.len(),"matters":snapshot.tracking.activities.len(),"trackingTrash":snapshot.tracking.trash.len(),
        "mattersSummary":snapshot.tracking.activities.iter().map(|m| json!({"id":m.id,"status":m.status,"sessionCount":m.sessions.as_ref().unwrap().len(),"effectiveMsAtCheckpoint":m.duration(now,None).unwrap(),"progress":m.sessions.as_ref().unwrap().iter().map(|s|&s.progress).collect::<Vec<_>>(),"resources":m.resources})).collect::<Vec<_>>()
    });
    fs::write(
        root.parent().unwrap().join("expected-snapshot.json"),
        serde_json::to_vec_pretty(&snapshot).unwrap(),
    )
    .unwrap();
    fs::write(
        root.parent().unwrap().join("expected-summary.json"),
        serde_json::to_vec_pretty(&summary).unwrap(),
    )
    .unwrap();
    fs::write(root.join("catch-preferences.json"), serde_json::to_vec_pretty(&json!({"transparency":100,"pinned":false,"width":480,"height":640,"main_position":{"x":120,"y":140},"bubble_position":{"x":180,"y":200}})).unwrap()).unwrap();
    fs::write(root.join("catch-ui-state.json"), serde_json::to_vec_pretty(&json!({"version":1,"page":"timeline","previousPage":"current","foregroundId":"matter-running","selectedMatterId":"matter-a","timelineDate":DAY,"activityName":"Synthetic unsaved activity","progressDrafts":{"matter-running:0":"Synthetic unsaved working draft"},"scroll":{"timeline:2026-11-20":150},"composer":{"text":"Synthetic unsaved todo","notes":"Synthetic draft note","urgent":false,"deadline":null},"composerExpanded":true,"backgroundOpen":true})).unwrap()).unwrap();
    fs::write(
        root.join("synthetic-extra.txt"),
        b"Unknown ordinary fixture file; preserve exact bytes.\r\n",
    )
    .unwrap();
    println!("{}", serde_json::to_string_pretty(&summary).unwrap());
}
