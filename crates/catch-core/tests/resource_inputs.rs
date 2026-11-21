use catch_core::{recurrence, resources::Resource, todos, tracking};
use serde_json::{json, Value};

fn resource(target: &str) -> Value {
    json!({"id":"ref", "kind":"web", "title":"参考", "target":target})
}
fn fields() -> Value {
    json!({"text":"阅读", "notes":"", "urgent":false, "deadline":null})
}
fn todo_apply(state: &todos::Document, command: Value) -> catch_core::Result<todos::Document> {
    state.apply(
        &serde_json::from_value(command).unwrap(),
        state.revision,
        todos::Context {
            now: 0,
            local_day: "2026-11-20",
            new_id: "todo",
        },
    )
}
fn tracking_apply(
    state: &tracking::Document,
    command: Value,
) -> catch_core::Result<tracking::Document> {
    state.apply(
        &serde_json::from_value(command).unwrap(),
        state.revision,
        tracking::Context {
            now: 0,
            new_id: "matter",
        },
    )
}
fn recurrence_command(
    state: &recurrence::Document,
    todos: &todos::Document,
    command: Value,
) -> catch_core::Result<recurrence::Candidate> {
    state.command(
        &serde_json::from_value(command).unwrap(),
        todos,
        state.revision,
        "2026-11-20",
        "rule",
    )
}

#[test]
fn new_resource_vectors_cannot_bypass_web_input_validation() {
    for target in [
        "https:example.com",
        "https:///example.com",
        "https://example.com/\tpath",
    ] {
        let resources = json!([resource(target)]);
        assert!(todo_apply(&todos::Document::default(), json!({"type":"create-with-resources", "payload":{"fields":fields(),"resources":resources}})).is_err());
        assert!(tracking_apply(
            &tracking::Document::default(),
            json!({"type":"start", "payload":{"name":"阅读","resources":resources}})
        )
        .is_err());
        assert!(recurrence_command(&recurrence::Document::default(), &todos::Document::default(), json!({"type":"create","payload":{"fields":fields(),"resources":resources,"schedule":{"kind":"daily"},"startsOn":"2026-11-20"}})).is_err());
    }
}

#[test]
fn new_resource_vectors_derive_an_optional_name() {
    let mut input = resource("https://example.com");
    input["title"] = json!("");
    let state = todo_apply(
        &todos::Document::default(),
        json!({"type":"create-with-resources", "payload":{"fields":fields(),"resources":[input]}}),
    )
    .unwrap();
    assert_eq!(state.todos[0].resources[0].title, "example.com");
}

#[test]
fn existing_resource_vectors_remain_compatible_but_changed_entries_are_strict() {
    let valid = resource("https://example.com");
    let legacy: Resource = serde_json::from_value(resource("https:example.com")).unwrap();
    assert!(legacy.validate().is_ok());
    let mut todo_state = todo_apply(
        &todos::Document::default(),
        json!({"type":"create-with-resources","payload":{"fields":fields(),"resources":[valid]}}),
    )
    .unwrap();
    todo_state.todos[0].resources = vec![legacy.clone()];
    assert!(todo_state.validate().is_ok());
    assert!(todo_apply(
        &todo_state,
        json!({"type":"set-resources","payload":{"id":"todo","resources":[legacy]}})
    )
    .is_ok());

    let mut matter_state = tracking_apply(
        &tracking::Document::default(),
        json!({"type":"start","payload":{"name":"阅读","resources":[valid]}}),
    )
    .unwrap();
    matter_state.activities[0].resources = vec![legacy.clone()];
    assert!(matter_state.validate().is_ok());
    assert!(tracking_apply(
        &matter_state,
        json!({"type":"set-resources","payload":{"id":"matter","resources":[legacy]}})
    )
    .is_ok());

    let mut candidate = recurrence_command(&recurrence::Document::default(), &todos::Document::default(), json!({"type":"create","payload":{"fields":fields(),"resources":[valid],"schedule":{"kind":"daily"},"startsOn":"2026-11-20"}})).unwrap();
    candidate.rules.templates[0].resources = vec![legacy.clone()];
    assert!(candidate.rules.validate_links(&candidate.todos).is_ok());
    let update = |resources: Value| json!({"type":"update","payload":{"id":"rule","fields":{"text":"新名称","notes":"","urgent":false,"deadline":null},"resources":resources,"schedule":{"kind":"every","days":2}}});
    let unchanged =
        recurrence_command(&candidate.rules, &candidate.todos, update(json!([legacy]))).unwrap();
    assert_eq!(
        unchanged.rules.templates[0].resources[0].target,
        "https:example.com"
    );
    assert_eq!(unchanged.rules.templates[0].fields.text, "新名称");

    for changed in [resource("https:///example.com"), json!({"title":"改名"})] {
        let mut input = serde_json::to_value(&legacy).unwrap();
        if changed.get("target").is_some() {
            input = changed;
        } else {
            input["title"] = json!("改名");
        }
        assert!(todo_apply(
            &todo_state,
            json!({"type":"set-resources","payload":{"id":"todo","resources":[input]}})
        )
        .is_err());
        assert!(tracking_apply(
            &matter_state,
            json!({"type":"set-resources","payload":{"id":"matter","resources":[input]}})
        )
        .is_err());
        assert!(
            recurrence_command(&candidate.rules, &candidate.todos, update(json!([input]))).is_err()
        );
    }
    let linked = tracking_apply(
        &tracking::Document::default(),
        json!({"type":"start","payload":{"name":"阅读","todoId":"todo","resources":[legacy]}}),
    )
    .unwrap();
    assert_eq!(
        linked.activities[0].resources[0].target,
        "https:example.com"
    );
}
