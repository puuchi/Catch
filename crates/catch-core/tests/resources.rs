use catch_core::resources::{validate_list, Command, Kind, Owner, Resource};
#[test]
fn supports_unicode_paths_network_folders_and_http_links_but_no_relative_or_script_targets() {
    for (kind, target) in [
        (Kind::File, r"D:\资料\阅读.pdf"),
        (Kind::Folder, r"\\server\share\材料"),
        (Kind::Web, "https://example.com/阅读?q=1#part"),
    ] {
        assert!(Resource::new("r", kind, target, None).is_ok(), "{target}");
    }
    for (kind, target) in [
        (Kind::File, "relative.txt"),
        (Kind::File, r"C:relative.txt"),
        (Kind::Web, "javascript:alert(1)"),
        (Kind::Web, "file:///D:/a.txt"),
        (Kind::Web, "https://user:secret@example.com/"),
        (Kind::File, "D:\\a\0.txt"),
        (Kind::File, r"\\.\PhysicalDrive0"),
    ] {
        assert!(Resource::new("r", kind, target, None).is_err(), "{target}");
    }
}
#[test]
fn relocation_preserves_identity_and_labels_and_removal_only_changes_the_list() {
    let original = Resource::new("r", Kind::File, r"D:\资料\旧版.pdf", Some("阅读材料")).unwrap();
    let relocated = Command::Relocate {
        owner: Owner::Matter { id: "a".into() },
        resource_id: "r".into(),
        target: r"D:\资料\新版.pdf".into(),
        title: None,
    }
    .apply(std::slice::from_ref(&original), "unused")
    .unwrap();
    assert_eq!(relocated[0].id, "r");
    assert_eq!(relocated[0].title, "阅读材料");
    assert_ne!(relocated[0].target, original.target);
    assert!(Command::Remove {
        owner: Owner::Matter { id: "a".into() },
        resource_id: "r".into()
    }
    .apply(&relocated, "unused")
    .unwrap()
    .is_empty());
}
#[test]
fn same_windows_path_is_not_added_twice_with_different_case_or_slashes() {
    let a = Resource::new("a", Kind::File, r"D:\Materials\A.pdf", None).unwrap();
    let b = Resource::new("b", Kind::File, "d:/materials/a.PDF", None).unwrap();
    assert!(validate_list(&[a, b]).is_err());
}

#[test]
fn editing_a_resource_saves_its_name_and_target_together() {
    let original =
        Resource::new("r", Kind::Web, "https://example.com/old", Some("旧名称")).unwrap();
    let command: Command = serde_json::from_value(serde_json::json!({
        "type":"relocate", "payload":{
            "owner":{"kind":"todo","id":"todo"}, "resourceId":"r",
            "target":"https://example.com/new", "title":" 新名称 "
        }
    }))
    .unwrap();
    let edited = command
        .apply(std::slice::from_ref(&original), "unused")
        .unwrap();
    assert_eq!(edited[0].id, original.id);
    assert_eq!(edited[0].title, "新名称");
    assert_eq!(edited[0].target, "https://example.com/new");
    let invalid: Command = serde_json::from_value(serde_json::json!({
        "type":"relocate", "payload":{
            "owner":{"kind":"todo","id":"todo"}, "resourceId":"r",
            "target":"https://example.com/new", "title":"  "
        }
    }))
    .unwrap();
    assert_eq!(
        invalid
            .apply(std::slice::from_ref(&original), "unused")
            .unwrap()[0]
            .title,
        "example.com"
    );
    let legacy: Command = serde_json::from_value(serde_json::json!({
        "type":"relocate", "payload":{
            "owner":{"kind":"todo","id":"todo"}, "resourceId":"r",
            "target":"https://example.com/new"
        }
    }))
    .unwrap();
    assert_eq!(
        legacy.apply(&[original], "unused").unwrap()[0].title,
        "旧名称"
    );
}

#[test]
fn shared_web_input_cases_match_the_frontend() {
    let rows: serde_json::Value = serde_json::from_str(include_str!(
        "../../../frontend/test/fixtures/resource-validation.json"
    ))
    .unwrap();
    for row in rows.as_array().unwrap() {
        let target = row["target"].as_str().unwrap();
        let result = Resource::new("r", Kind::Web, target, row["title"].as_str());
        if let Some(error) = row["error"].as_str() {
            assert_eq!(
                result.unwrap_err(),
                if error == "empty" {
                    "先填写网页地址"
                } else {
                    "网页地址格式不正确，例如 https://example.com"
                },
                "{target}"
            );
        } else {
            let resource = result.unwrap();
            assert_eq!(resource.title, row["expectedTitle"].as_str().unwrap());
            assert_eq!(resource.target, target.trim());
        }
    }
}

#[test]
fn address_validation_precedes_name_and_does_not_change_legacy_read_validation() {
    let long = "字".repeat(201);
    assert_eq!(
        Resource::new("r", Kind::Web, "12345", Some(&long)).unwrap_err(),
        "网页地址格式不正确，例如 https://example.com"
    );
    for title in [long, "🌱".repeat(101)] {
        assert_eq!(
            Resource::new("r", Kind::Web, "https://example.com", Some(&title)).unwrap_err(),
            "资料名称须为 1–200 个字符"
        );
    }
    assert!(Resource::new(
        "r",
        Kind::Web,
        "https://example.com",
        Some(&"🌱".repeat(100))
    )
    .is_ok());
    let legacy = Resource {
        id: "r".into(),
        kind: Kind::Web,
        title: "旧地址".into(),
        target: "https:example.com".into(),
    };
    assert!(legacy.validate().is_ok());
    assert!(Resource::new("r", Kind::Web, &legacy.target, None).is_err());
    let mut invalid_old_title = legacy;
    invalid_old_title.title = "字".repeat(201);
    let corrected = Command::Relocate {
        owner: Owner::Todo { id: "todo".into() },
        resource_id: "r".into(),
        target: "https://example.com/new".into(),
        title: Some("新名称".into()),
    }
    .apply(&[invalid_old_title], "unused")
    .unwrap();
    assert_eq!(corrected[0].title, "新名称");
}
