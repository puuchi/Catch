use catch_storage::backup::{
    self, BackupMetadata, ProfileFiles, MAX_BACKUPS, MAX_BYTES, MAX_FILES,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

fn metadata() -> BackupMetadata {
    BackupMetadata {
        reason: "integration-test".into(),
        created_at: "2026-11-21T00:00:00Z".into(),
        app_version: "test".into(),
        source_commit: "synthetic".into(),
        profile_kind: "temporary-test".into(),
        ..Default::default()
    }
}
fn put(root: &Path, name: &str, bytes: &[u8]) {
    fs::write(root.join(name), bytes).unwrap();
}
fn change_manifest(path: &Path, change: impl FnOnce(&mut Value)) {
    let file = path.join("manifest.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    change(&mut manifest);
    fs::write(file, serde_json::to_vec(&manifest).unwrap()).unwrap();
}

#[test]
fn complete_snapshot_and_export_preserve_raw_bytes_without_copying_source_material() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("profile");
    fs::create_dir(&root).unwrap();
    let source = temp.path().join("private-source-document.txt");
    fs::write(&source, b"source content must stay outside backup").unwrap();
    let todo =
        serde_json::to_vec(&json!({"resources":[{"target":source.to_string_lossy()}]})).unwrap();
    put(&root, "todos.json", &todo);
    put(&root, "activity-log.json", b"  {\"custom\":true}\r\n");
    put(&root, "unknown-vendor-file.bin", &[0, 255, 13, 10, 88]);
    put(&root, "catch-ui-state.json", b"{\"draft\":\"unsaved\"}");
    put(&root, ".catch-write.lock", b"lock");
    fs::create_dir(root.join(".catch-staging")).unwrap();
    put(&root.join(".catch-staging"), "uncommitted", b"excluded");

    let original = backup::read_profile(&root).unwrap();
    assert_eq!(original.len(), 4);
    let created = backup::create(&root, metadata()).unwrap();
    assert_eq!(
        created.path.file_name().unwrap().to_str().unwrap(),
        created.manifest.id
    );
    let verified = backup::verify(&created.path).unwrap();
    assert_eq!(verified.files, original);
    assert_eq!(verified.files["todos.json"], todo);
    assert_eq!(verified.manifest.integrity, "raw-byte-snapshot");
    assert!(verified
        .manifest
        .missing
        .iter()
        .any(|name| name == "archive.json"));
    assert!(!created
        .path
        .join("files/private-source-document.txt")
        .exists());
    assert_eq!(
        fs::read(&source).unwrap(),
        b"source content must stay outside backup"
    );
    assert_eq!(backup::read_profile(&root).unwrap(), original);
    assert_eq!(backup::list(&root).unwrap().len(), 1);

    let exported = temp.path().join("export");
    backup::export(&created.path, &exported).unwrap();
    assert_eq!(backup::verify(&exported).unwrap().files, original);
    assert!(backup::export(&created.path, &exported).is_err());
    assert_eq!(backup::verify(&exported).unwrap().files, original);
}

#[test]
fn malformed_manifest_and_wrong_content_hash_are_rejected_without_touching_profile() {
    for corrupt_manifest in [true, false] {
        let temp = tempfile::tempdir().unwrap();
        put(temp.path(), "todos.json", b"original");
        let original = backup::read_profile(temp.path()).unwrap();
        let snapshot = backup::create(temp.path(), metadata()).unwrap();
        if corrupt_manifest {
            put(&snapshot.path, "manifest.json", b"{broken");
        } else {
            // Equal-length content proves the digest, rather than size alone, is checked.
            put(&snapshot.path.join("files"), "todos.json", b"modified");
        }
        assert!(backup::verify(&snapshot.path).is_err());
        assert_eq!(backup::read_profile(temp.path()).unwrap(), original);
    }
}

#[test]
fn unsafe_duplicate_and_inconsistent_manifest_entries_are_rejected() {
    for mode in [
        "traversal",
        "absolute",
        "duplicate",
        "case-duplicate",
        "missing",
        "version",
    ] {
        let temp = tempfile::tempdir().unwrap();
        put(temp.path(), "todos.json", b"[]");
        let snapshot = backup::create(temp.path(), metadata()).unwrap();
        change_manifest(&snapshot.path, |manifest| match mode {
            "traversal" => manifest["files"][0]["name"] = json!("../outside.json"),
            "absolute" => manifest["files"][0]["name"] = json!("C:\\outside.json"),
            "duplicate" | "case-duplicate" => {
                let mut duplicate = manifest["files"][0].clone();
                if mode == "case-duplicate" {
                    duplicate["name"] = json!("TODOS.JSON");
                }
                manifest["files"].as_array_mut().unwrap().push(duplicate);
                manifest["total_bytes"] = json!(4);
            }
            "missing" => manifest["missing"]
                .as_array_mut()
                .unwrap()
                .push(json!("todos.json")),
            "version" => manifest["version"] = json!(999),
            _ => unreachable!(),
        });
        assert!(backup::verify(&snapshot.path).is_err(), "accepted {mode}");
        assert_eq!(fs::read(temp.path().join("todos.json")).unwrap(), b"[]");
        assert!(!temp.path().join("outside.json").exists());
    }
}

#[test]
fn undeclared_backup_files_and_unknown_profile_directories_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    put(temp.path(), "todos.json", b"[]");
    let snapshot = backup::create(temp.path(), metadata()).unwrap();
    put(&snapshot.path.join("files"), "undeclared.txt", b"extra");
    assert!(backup::verify(&snapshot.path).is_err());

    let profile = tempfile::tempdir().unwrap();
    fs::create_dir(profile.path().join("unknown-directory")).unwrap();
    put(
        &profile.path().join("unknown-directory"),
        "keep.txt",
        b"do not omit",
    );
    assert!(backup::read_profile(profile.path()).is_err());
    assert!(backup::create(profile.path(), metadata()).is_err());
    assert!(!profile.path().join("backups").exists());
    assert_eq!(
        fs::read(profile.path().join("unknown-directory/keep.txt")).unwrap(),
        b"do not omit"
    );
}

#[test]
fn oversized_file_length_and_file_count_are_rejected_before_commit() {
    let temp = tempfile::tempdir().unwrap();
    let oversized = fs::File::create(temp.path().join("oversized.bin")).unwrap();
    // Extend the file without allocating a matching test input buffer.
    oversized.set_len(MAX_BYTES + 1).unwrap();
    assert!(backup::read_profile(temp.path()).is_err());
    assert!(backup::create(temp.path(), metadata()).is_err());
    assert_eq!(oversized.metadata().unwrap().len(), MAX_BYTES + 1);
    assert!(!temp.path().join("backups").exists());

    let clean = tempfile::tempdir().unwrap();
    let too_many: ProfileFiles = (0..=MAX_FILES)
        .map(|n| (format!("file-{n}.txt"), vec![]))
        .collect();
    assert!(backup::commit(clean.path(), &ProfileFiles::new(), &too_many).is_err());
    assert_eq!(fs::read_dir(clean.path()).unwrap().count(), 0);
}

#[test]
fn restore_preserves_unknown_current_files_but_removes_absent_managed_files_and_backups() {
    let temp = tempfile::tempdir().unwrap();
    put(temp.path(), "todos.json", b"old todos");
    put(
        temp.path(),
        "unknown-present-in-snapshot.txt",
        b"old unknown",
    );
    let snapshot = backup::create(temp.path(), metadata()).unwrap();
    let verified = backup::verify(&snapshot.path).unwrap();
    put(temp.path(), "todos.json", b"new todos");
    put(
        temp.path(),
        "unknown-present-in-snapshot.txt",
        b"new unknown",
    );
    put(temp.path(), "unknown-added-later.bin", &[1, 2, 3]);
    for file in [
        "archive.json",
        "catch-recurrences.json",
        "catch-finish-receipts.json",
        "catch-companion.json",
        "catch-companion.json.bak",
        "catch-reminders.json",
        "catch-reminders.json.bak",
        "todos.json.bak",
        "activity-log.json.v1-backup-new.json",
    ] {
        put(temp.path(), file, b"newer managed data");
    }
    let current = backup::read_profile(temp.path()).unwrap();
    let desired = backup::restore_files(&current, &verified);
    assert_eq!(desired["todos.json"], b"old todos");
    assert_eq!(desired["unknown-present-in-snapshot.txt"], b"old unknown");
    assert_eq!(desired["unknown-added-later.bin"], [1, 2, 3]);
    assert_eq!(desired.len(), 3);
    backup::commit(temp.path(), &current, &desired).unwrap();
    assert_eq!(backup::read_profile(temp.path()).unwrap(), desired);
    assert!(!backup::recover(temp.path()).unwrap());
    assert!(!temp.path().join("catch-restore-pending.json").exists());
    assert_eq!(
        backup::verify(&snapshot.path).unwrap().files,
        verified.files
    );
}

#[test]
fn changed_preimage_refuses_commit_and_preserves_external_edit() {
    let temp = tempfile::tempdir().unwrap();
    put(temp.path(), "todos.json", b"original");
    let before = backup::read_profile(temp.path()).unwrap();
    let mut after = before.clone();
    after.insert("todos.json".into(), b"restore target".to_vec());
    put(temp.path(), "todos.json", b"external edit");
    assert!(backup::commit(temp.path(), &before, &after).is_err());
    assert_eq!(
        fs::read(temp.path().join("todos.json")).unwrap(),
        b"external edit"
    );
    assert!(!temp.path().join("catch-restore-pending.json").exists());
    assert!(!temp.path().join(".catch-staging").exists());
    assert!(!backup::recover(temp.path()).unwrap());
}

#[test]
fn eleventh_backup_is_refused_without_evicting_existing_snapshots() {
    let temp = tempfile::tempdir().unwrap();
    put(temp.path(), "todos.json", b"[]");
    for _ in 0..MAX_BACKUPS {
        backup::create(temp.path(), metadata()).unwrap();
    }
    let before = backup::list(temp.path()).unwrap();
    assert_eq!(before.len(), MAX_BACKUPS);
    assert!(backup::create(temp.path(), metadata()).is_err());
    let after = backup::list(temp.path()).unwrap();
    let mut original_paths: Vec<_> = before.iter().map(|b| b.path.clone()).collect();
    let mut remaining_paths: Vec<_> = after.iter().map(|b| b.path.clone()).collect();
    original_paths.sort();
    remaining_paths.sort();
    assert_eq!(original_paths, remaining_paths);
    for snapshot in after {
        assert_eq!(
            backup::verify(&snapshot.path).unwrap().files["todos.json"],
            b"[]"
        );
    }
}

#[test]
fn startup_retention_rotates_only_old_unprotected_startup_snapshots() {
    let temp = tempfile::tempdir().unwrap();
    put(temp.path(), "todos.json", b"[]");
    let mut snapshots = vec![];
    for index in 0..MAX_BACKUPS {
        let mut info = metadata();
        info.reason = if index == 3 { "manual" } else { "startup" }.into();
        info.created_at = format!("2026-11-21T00:{index:02}:00Z");
        info.format_fingerprint = "v3-baseline".into();
        info.writer_generation = 1;
        snapshots.push(backup::create(temp.path(), info).unwrap());
    }
    let mut next = metadata();
    next.reason = "startup".into();
    next.created_at = "2026-11-21T01:00:00Z".into();
    next.format_fingerprint = "v3-baseline".into();
    next.writer_generation = 1;
    let latest = backup::create(temp.path(), next).unwrap();
    let retained = backup::list(temp.path()).unwrap();
    assert_eq!(retained.len(), MAX_BACKUPS);
    assert!(
        snapshots[0].path.exists(),
        "first format baseline must survive"
    );
    assert!(
        !snapshots[1].path.exists(),
        "oldest unprotected startup should rotate"
    );
    assert!(snapshots[3].path.exists(), "manual snapshots must survive");
    assert!(latest.path.exists());
    for snapshot in retained {
        assert_eq!(
            backup::verify(&snapshot.path).unwrap().files["todos.json"],
            b"[]"
        );
    }
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Requires Windows symlink privilege/Developer Mode; local creation failed with OS error 1314"
)]
fn profile_symlink_is_rejected_when_link_creation_is_available() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("profile");
    fs::create_dir(&root).unwrap();
    let external = temp.path().join("external.txt");
    fs::write(&external, b"external secret").unwrap();
    #[cfg(windows)]
    let result = std::os::windows::fs::symlink_file(&external, root.join("linked.txt"));
    #[cfg(unix)]
    let result = std::os::unix::fs::symlink(&external, root.join("linked.txt"));
    #[cfg(not(any(windows, unix)))]
    let result: std::io::Result<()> = Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "symlink test unavailable",
    ));
    result.expect("symlink fixture unavailable; link rejection was not exercised");
    assert!(backup::read_profile(&root).is_err());
    assert!(backup::create(&root, metadata()).is_err());
    assert!(!root.join("backups").exists());
    assert_eq!(fs::read(&external).unwrap(), b"external secret");
}
