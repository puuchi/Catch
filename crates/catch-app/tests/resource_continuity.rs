use catch_app::{profile, Context, ErrorCode, Request, Service, UserCommand};
use catch_core::{
    resources::{Command, Kind, Owner},
    todos, tracking,
};
use catch_storage::Disk;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

#[derive(Default)]
struct Memory {
    files: BTreeMap<String, Vec<u8>>,
    events: Vec<String>,
    fault: Option<(usize, bool)>,
}
#[derive(Default)]
struct MemoryDisk(Mutex<Memory>);
impl MemoryDisk {
    fn event(&self, name: String, after: bool) -> Result<(), String> {
        let mut memory = self.0.lock().unwrap();
        let index = if after {
            memory.events.len() - 1
        } else {
            memory.events.push(name);
            memory.events.len() - 1
        };
        if memory.fault == Some((index, after)) {
            memory.fault = None;
            return Err("injected I/O failure".into());
        }
        Ok(())
    }
    fn arm(&self, fault: Option<(usize, bool)>) {
        let mut m = self.0.lock().unwrap();
        m.events.clear();
        m.fault = fault;
    }
    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        self.0.lock().unwrap().files.clone()
    }
    fn business(&self) -> Vec<Option<Vec<u8>>> {
        let m = self.0.lock().unwrap();
        [
            "activity-log.json",
            "todos.json",
            "archive.json",
            "catch-recurrences.json",
        ]
        .into_iter()
        .map(|name| m.files.get(name).cloned())
        .collect()
    }
}
impl Disk for MemoryDisk {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        self.event(format!("read:{name}"), false)?;
        let bytes = self.0.lock().unwrap().files.get(name).cloned();
        self.event(String::new(), true)?;
        Ok(bytes)
    }
    fn write_atomic(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        self.event(format!("write:{name}"), false)?;
        self.0
            .lock()
            .unwrap()
            .files
            .insert(name.into(), bytes.to_vec());
        self.event(String::new(), true)
    }
    fn remove(&self, name: &str) -> Result<(), String> {
        self.event(format!("remove:{name}"), false)?;
        self.0.lock().unwrap().files.remove(name);
        self.event(String::new(), true)
    }
}
fn context(id: &str) -> Context<'_> {
    Context {
        now: 0,
        local_day: "1970-01-01",
        new_id: id,
    }
}
fn execute(service: &mut Service, id: &str, revision: u64, operation: UserCommand) {
    service
        .execute(
            Request {
                request_id: id.into(),
                expected_revision: revision,
                operation,
            },
            context(id),
        )
        .unwrap();
}
fn todo(service: &mut Service, id: &str, command: todos::Command) {
    execute(
        service,
        id,
        service.snapshot().todos.revision,
        UserCommand::Todos(command),
    );
}
fn track(service: &mut Service, id: &str, command: tracking::Command) {
    execute(
        service,
        id,
        service.snapshot().tracking.revision,
        UserCommand::Tracking(command),
    );
}
fn resource(service: &mut Service, id: &str, shared: bool, command: Command) {
    let state = service.snapshot();
    execute(
        service,
        id,
        if shared {
            state.todos.revision
        } else {
            state.tracking.revision
        },
        UserCommand::Resources(command),
    );
}
fn attach(owner: Owner, target: &str) -> Command {
    Command::Attach {
        owner,
        kind: Kind::Web,
        target: target.into(),
        title: None,
    }
}
fn source() -> Owner {
    Owner::Todo { id: "todo".into() }
}
fn matter(id: &str) -> Owner {
    Owner::Matter { id: id.into() }
}
fn fixture() -> (Arc<MemoryDisk>, Service) {
    let disk = Arc::new(MemoryDisk::default());
    disk.0.lock().unwrap().files =
        profile::prepare_generation2(Default::default(), context("upgrade")).unwrap();
    let mut service = Service::open(disk.clone(), context("startup")).unwrap();
    todo(
        &mut service,
        "todo",
        todos::Command::Create(todos::Fields {
            text: "Synthetic work".into(),
            notes: String::new(),
            urgent: false,
            deadline: None,
        }),
    );
    execute(
        &mut service,
        "shared",
        1,
        UserCommand::Resources(attach(source(), "https://example.com/shared")),
    );
    for id in ["a", "b"] {
        track(
            &mut service,
            id,
            tracking::Command::Start {
                name: "ignored".into(),
                todo_id: Some("todo".into()),
                resources: vec![],
            },
        );
        track(
            &mut service,
            &format!("pause-{id}"),
            tracking::Command::Pause {
                reason: "manual".into(),
                cutoff: None,
            },
        );
    }
    (disk, service)
}

fn note_fixture() -> (Arc<MemoryDisk>, Service) {
    let (disk, service) = fixture();
    let mut notes = catch_app::companion_data::Document::default();
    notes
        .save_note("record", "Synthetic conversion\nFull original note", 0)
        .unwrap();
    disk.write_atomic(
        catch_app::companion_data::FILE,
        &serde_json::to_vec(&notes).unwrap(),
    )
    .unwrap();
    (disk, service)
}
fn conversion_files(disk: &MemoryDisk) -> Vec<Option<Vec<u8>>> {
    let mut files = disk.business();
    files.push(disk.files().get(catch_app::companion_data::FILE).cloned());
    files
}

#[test]
fn note_conversion_is_idempotent_and_never_reopens_or_pauses_running_work() {
    let (disk, mut service) = note_fixture();
    track(
        &mut service,
        "running",
        tracking::Command::Start {
            name: "Ongoing context".into(),
            todo_id: None,
            resources: vec![],
        },
    );
    let tracking = service.snapshot().tracking;
    service
        .convert_note("record", 0, context("converted"))
        .unwrap();
    assert_eq!(
        service.snapshot().tracking,
        tracking,
        "conversion must not reopen Service or checkpoint/pause work"
    );
    let state = service.snapshot();
    let created = state
        .todos
        .todos
        .iter()
        .find(|todo| todo.id == "converted")
        .unwrap();
    assert_eq!(created.text, "Synthetic conversion");
    assert_eq!(created.notes, "Synthetic conversion\nFull original note");
    assert_eq!(created.extra["sourceNoteId"], "record");
    let notes = catch_app::companion_data::Store::open(disk.as_ref())
        .unwrap()
        .value;
    assert_eq!(notes.records[0].todo_id.as_deref(), Some("converted"));
    assert_eq!(
        notes.records[0].text,
        "Synthetic conversion\nFull original note"
    );
    let before = disk.files();
    service
        .convert_note("record", 0, context("different-new-id"))
        .unwrap();
    assert_eq!(disk.files(), before);
    assert_eq!(service.snapshot().todos.todos.len(), 2);
    let prepared = profile::prepare_generation2(disk.files(), context("reload")).unwrap();
    let restored: catch_app::companion_data::Document =
        serde_json::from_slice(&prepared[catch_app::companion_data::FILE]).unwrap();
    assert_eq!(restored.records[0].todo_id, notes.records[0].todo_id);
}

#[test]
fn concurrent_conversion_retries_create_exactly_one_destination_and_keep_long_source() {
    let (disk, service) = note_fixture();
    let service = Arc::new(Mutex::new(service));
    let threads: Vec<_> = (0..2)
        .map(|index| {
            let service = service.clone();
            std::thread::spawn(move || {
                service
                    .lock()
                    .unwrap()
                    .convert_note("record", 0, context(&format!("converted-{index}")))
                    .is_ok()
            })
        })
        .collect();
    for thread in threads {
        assert!(thread.join().unwrap());
    }
    assert_eq!(service.lock().unwrap().snapshot().todos.todos.len(), 2);
    let notes = catch_app::companion_data::Store::open(disk.as_ref())
        .unwrap()
        .value;
    let id = notes.records[0].todo_id.as_ref().unwrap();
    assert_eq!(
        service
            .lock()
            .unwrap()
            .snapshot()
            .todos
            .todos
            .iter()
            .filter(|todo| todo.id == *id)
            .count(),
        1
    );
    let (disk, mut service) = note_fixture();
    let mut source = catch_app::companion_data::Store::open(disk.as_ref()).unwrap();
    let mut next = source.value.clone();
    next.records[0].text = "长".repeat(8000);
    source.save(disk.as_ref(), next).unwrap();
    service
        .convert_note("record", 1, context("long-converted"))
        .unwrap();
    let notes = catch_app::companion_data::Store::open(disk.as_ref())
        .unwrap()
        .value;
    assert_eq!(notes.records[0].text, "长".repeat(8000));
    assert_eq!(
        service
            .snapshot()
            .todos
            .todos
            .iter()
            .find(|todo| todo.id == "long-converted")
            .unwrap()
            .text
            .encode_utf16()
            .count(),
        80
    );
}

#[test]
fn note_conversion_all_io_failures_and_profile_recovery_keep_todo_and_source_marker_atomic() {
    let (disk, mut service) = note_fixture();
    let before = conversion_files(&disk);
    disk.arm(None);
    service
        .convert_note("record", 0, context("converted"))
        .unwrap();
    let events = disk.0.lock().unwrap().events.clone();
    let after = conversion_files(&disk);
    for (boundary, event) in events.iter().enumerate() {
        for after_io in [false, true] {
            let (disk, mut service) = note_fixture();
            disk.arm(Some((boundary, after_io)));
            assert!(
                service
                    .convert_note("record", 0, context("converted"))
                    .is_err(),
                "{boundary} {event} after={after_io}"
            );
            disk.arm(None);
            // The same detached candidate path used for backup/upgrade must recover both files.
            let original = disk.files();
            let prepared =
                profile::prepare_generation2(original.clone(), context("reload")).unwrap();
            assert_eq!(
                disk.files(),
                original,
                "detached preparation must not mutate originals"
            );
            let notes: catch_app::companion_data::Document =
                serde_json::from_slice(&prepared[catch_app::companion_data::FILE]).unwrap();
            let rows: Vec<todos::Todo> = serde_json::from_slice(&prepared["todos.json"]).unwrap();
            assert_eq!(
                notes.records[0].todo_id.is_some(),
                rows.iter().any(|todo| todo.id == "converted"),
                "candidate mismatch at {boundary} {event}"
            );
            let mut reopened = Service::open(disk.clone(), context("reopen")).unwrap();
            let actual = conversion_files(&disk);
            assert!(
                actual == before || actual == after,
                "mixed disk state at {boundary} {event} after={after_io}"
            );
            reopened
                .convert_note("record", 0, context("converted"))
                .unwrap();
            assert_eq!(reopened.snapshot().todos.todos.len(), 2);
            assert_eq!(
                catch_app::companion_data::Store::open(disk.as_ref())
                    .unwrap()
                    .value
                    .records[0]
                    .todo_id
                    .as_deref(),
                Some("converted")
            );
        }
    }
}

#[test]
fn shared_updates_local_opt_out_archived_source_and_actual_owner_revision_are_consistent() {
    let (disk, mut service) = fixture();
    let history: Vec<_> = service
        .snapshot()
        .tracking
        .activities
        .iter()
        .map(|row| (row.id.clone(), row.sessions.clone()))
        .collect();
    assert!(service
        .snapshot()
        .tracking
        .activities
        .iter()
        .all(|row| row.resources.is_empty()));
    let wrong_revision = service.snapshot().tracking.revision;
    assert_ne!(wrong_revision, service.snapshot().todos.revision);
    let before = disk.files();
    let error = service
        .execute(
            Request {
                request_id: "wrong-owner-revision".into(),
                expected_revision: wrong_revision,
                operation: UserCommand::Resources(attach(matter("a"), "https://example.com/new")),
            },
            context("new"),
        )
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Conflict);
    assert_eq!(disk.files(), before);
    resource(
        &mut service,
        "shared-new",
        true,
        attach(matter("a"), "https://example.com/new"),
    );
    for id in ["a", "b"] {
        let rows = service.effective_resources(id).unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| row.owner == source()));
    }
    resource(
        &mut service,
        "local",
        false,
        Command::AttachLocal {
            owner: matter("a"),
            kind: Kind::Web,
            target: "https://example.com/local".into(),
            title: None,
        },
    );
    assert_eq!(service.effective_resources("a").unwrap().len(), 3);
    assert_eq!(service.effective_resources("b").unwrap().len(), 2);
    todo(
        &mut service,
        "done",
        todos::Command::Complete {
            id: "todo".into(),
            done: true,
        },
    );
    todo(&mut service, "archive", todos::Command::Archive);
    let revision = service.snapshot().todos.revision;
    execute(
        &mut service,
        "relocate",
        revision,
        UserCommand::Resources(Command::Relocate {
            owner: source(),
            resource_id: "shared".into(),
            target: "https://example.com/moved".into(),
            title: Some("Moved".into()),
        }),
    );
    assert_eq!(
        service
            .resource_for_open(&source(), "shared")
            .unwrap()
            .target,
        "https://example.com/moved"
    );
    assert!(service
        .effective_resources("b")
        .unwrap()
        .iter()
        .any(|row| row.resource.target.ends_with("/moved")));
    let after: Vec<_> = service
        .snapshot()
        .tracking
        .activities
        .iter()
        .map(|row| (row.id.clone(), row.sessions.clone()))
        .collect();
    assert_eq!(
        after, history,
        "resource changes never rewrite session history"
    );
}

#[test]
fn deleting_maximum_shared_and_local_references_preserves_64_through_storage_and_reopen() {
    let (disk, service) = fixture();
    drop(service);
    {
        let mut memory = disk.0.lock().unwrap();
        let mut activity: tracking::Document =
            serde_json::from_slice(&memory.files["activity-log.json"]).unwrap();
        let mut records: Vec<todos::Todo> =
            serde_json::from_slice(&memory.files["todos.json"]).unwrap();
        let list = |prefix: &str| {
            (0..32)
                .map(|index| {
                    catch_core::resources::Resource::new(
                        &format!("{prefix}-{index}"),
                        Kind::Web,
                        &format!("https://example.com/{prefix}/{index}"),
                        None,
                    )
                    .unwrap()
                })
                .collect()
        };
        activity.activities[0].resources = list("local");
        records[0].resources = list("shared");
        memory.files.insert(
            "activity-log.json".into(),
            serde_json::to_vec(&activity).unwrap(),
        );
        memory
            .files
            .insert("todos.json".into(), serde_json::to_vec(&records).unwrap());
    }
    let mut service = Service::open(disk.clone(), context("reopen")).unwrap();
    delete_source(&mut service);
    assert_eq!(service.effective_resources("a").unwrap().len(), 64);
    let mut reopened = Service::open(disk, context("reopen-again")).unwrap();
    assert_eq!(reopened.effective_resources("a").unwrap().len(), 64);
    resource(
        &mut reopened,
        "remove-preserved",
        false,
        Command::Remove {
            owner: matter("a"),
            resource_id: "shared-0".into(),
        },
    );
    assert_eq!(reopened.effective_resources("a").unwrap().len(), 63);
}

#[test]
fn unlink_one_and_delete_source_preserve_all_active_and_recycled_matter_references() {
    let (disk, mut service) = fixture();
    resource(
        &mut service,
        "unlink",
        false,
        Command::DetachTodo { owner: matter("a") },
    );
    resource(
        &mut service,
        "shared-delete",
        true,
        Command::Remove {
            owner: source(),
            resource_id: "shared".into(),
        },
    );
    assert_eq!(service.effective_resources("a").unwrap().len(), 1);
    assert!(service.effective_resources("b").unwrap().is_empty());
    resource(
        &mut service,
        "replacement",
        true,
        attach(source(), "https://example.com/replacement"),
    );
    track(
        &mut service,
        "recycle-b",
        tracking::Command::Remove { id: "b".into() },
    );
    todo(
        &mut service,
        "trash-todo",
        todos::Command::Trash { id: "todo".into() },
    );
    let state = service.snapshot();
    assert!(state.tracking.activities[0].todo_id.is_none());
    assert!(state.tracking.trash[0].activity.todo_id.is_none());
    assert_eq!(
        state.tracking.trash[0].activity.resources[0].target,
        "https://example.com/replacement"
    );
    todo(
        &mut service,
        "delete-todo",
        todos::Command::Delete { id: "todo".into() },
    );
    let reopened = Service::open(disk, context("reopen")).unwrap();
    assert_eq!(reopened.effective_resources("a").unwrap().len(), 1);
    assert_eq!(reopened.effective_resources("b").unwrap().len(), 1);
}

#[test]
fn resource_transaction_io_failures_never_report_success_and_restart_recovers_one_complete_state() {
    let (disk, mut service) = fixture();
    let before = disk.business();
    let request = Request {
        request_id: "delete-source".into(),
        expected_revision: service.snapshot().todos.revision,
        operation: UserCommand::Todos(todos::Command::Trash { id: "todo".into() }),
    };
    disk.arm(None);
    service
        .execute(request.clone(), context("delete-source"))
        .unwrap();
    let events = disk.0.lock().unwrap().events.clone();
    let after = disk.business();
    assert_ne!(before, after);
    for (boundary, event) in events.iter().enumerate() {
        for after_io in [false, true] {
            let (disk, mut service) = fixture();
            disk.arm(Some((boundary, after_io)));
            let result = service.execute(request.clone(), context("delete-source"));
            assert!(result.is_err(), "{boundary}: {} after={after_io}", event);
            disk.arm(None);
            let recovered = Service::open(disk.clone(), context("reopen")).unwrap();
            let actual = disk.business();
            assert!(
                actual == before || actual == after,
                "mixed state at {boundary}: {} after={after_io}",
                event
            );
            let deleted = recovered.snapshot().todos.todos[0].deleted_at.is_some();
            for id in ["a", "b"] {
                let refs = recovered.effective_resources(id).unwrap();
                assert_eq!(refs.len(), 1);
                assert_eq!(refs[0].owner, if deleted { matter(id) } else { source() });
            }
        }
    }
}

struct BoundaryDisk {
    disk: catch_storage::FileDisk,
    writes: Mutex<usize>,
    crash: Option<usize>,
    old_reader: Option<(std::path::PathBuf, std::path::PathBuf)>,
}
impl BoundaryDisk {
    fn persisted(&self) {
        let mut writes = self.writes.lock().unwrap();
        *writes += 1;
        if let Some((executable, root)) = &self.old_reader {
            let original = catch_storage::backup::read_profile(root).unwrap();
            let mut process = std::process::Command::new(executable)
                .env("CATCH_DATA_DIR", root)
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let start = std::time::Instant::now();
            loop {
                if process.try_wait().unwrap().is_some() {
                    break;
                }
                if start.elapsed() > std::time::Duration::from_secs(10) {
                    process.kill().unwrap();
                    process.wait().unwrap();
                    panic!("old exe did not refuse resource boundary {}", *writes);
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            let output = process.wait_with_output().unwrap();
            let diagnostic = String::from_utf8_lossy(&output.stderr);
            assert!(
                !output.status.success(),
                "boundary {}: exit0 is not refusal evidence",
                *writes
            );
            assert!(
                diagnostic.contains("结束恢复日志无效")
                    || diagnostic.contains("无法识别结束回执版本"),
                "boundary {}: {diagnostic}",
                *writes
            );
            assert_eq!(
                catch_storage::backup::read_profile(root).unwrap(),
                original,
                "old reader changed boundary {}",
                *writes
            );
        }
        if self.crash == Some(*writes) {
            std::process::exit(73);
        }
    }
}
impl Disk for BoundaryDisk {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        self.disk.read(name)
    }
    fn write_atomic(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        self.disk.write_atomic(name, bytes)?;
        self.persisted();
        Ok(())
    }
    fn remove(&self, name: &str) -> Result<(), String> {
        self.disk.remove(name)?;
        self.persisted();
        Ok(())
    }
}
fn file_fixture(root: &std::path::Path) {
    let (disk, _) = fixture();
    for (name, bytes) in disk.files() {
        std::fs::write(root.join(name), bytes).unwrap();
    }
}
fn delete_source(service: &mut Service) {
    todo(
        service,
        "delete-source",
        todos::Command::Trash { id: "todo".into() },
    );
}

#[test]
fn resource_crash_child() {
    let Some(root) = std::env::var_os("CATCH_RESOURCE_CRASH_ROOT") else {
        return;
    };
    let boundary = std::env::var("CATCH_RESOURCE_CRASH_BOUNDARY")
        .unwrap()
        .parse()
        .unwrap();
    let disk = Arc::new(BoundaryDisk {
        disk: catch_storage::FileDisk::new(root).unwrap(),
        writes: Mutex::new(0),
        crash: Some(boundary),
        old_reader: None,
    });
    let mut service = Service::open(disk, context("reopen")).unwrap();
    if std::env::var_os("CATCH_NOTE_CONVERSION").is_some() {
        service
            .convert_note("record", 0, context("converted"))
            .unwrap();
    } else {
        delete_source(&mut service);
    }
    panic!("did not reach crash boundary");
}

#[test]
fn real_process_termination_at_every_note_conversion_boundary_preserves_one_todo_identity() {
    let seed = |root: &std::path::Path| {
        let (disk, _) = note_fixture();
        for (name, bytes) in disk.files() {
            std::fs::write(root.join(name), bytes).unwrap();
        }
    };
    let probe = tempfile::tempdir().unwrap();
    seed(probe.path());
    let disk = Arc::new(BoundaryDisk {
        disk: catch_storage::FileDisk::new(probe.path()).unwrap(),
        writes: Mutex::new(0),
        crash: None,
        old_reader: None,
    });
    let mut service = Service::open(disk.clone(), context("reopen")).unwrap();
    service
        .convert_note("record", 0, context("converted"))
        .unwrap();
    let count = *disk.writes.lock().unwrap();
    for boundary in 1..=count {
        let directory = tempfile::tempdir().unwrap();
        seed(directory.path());
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "resource_crash_child"])
            .env("CATCH_RESOURCE_CRASH_ROOT", directory.path())
            .env("CATCH_RESOURCE_CRASH_BOUNDARY", boundary.to_string())
            .env("CATCH_NOTE_CONVERSION", "1")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(73), "boundary {boundary}");
        catch_storage::backup::recover_generation2(directory.path()).unwrap();
        let disk = Arc::new(catch_storage::FileDisk::new(directory.path()).unwrap());
        let mut service = Service::open(disk.clone(), context("reopen")).unwrap();
        service
            .convert_note("record", 0, context("other-id"))
            .unwrap();
        assert_eq!(service.snapshot().todos.todos.len(), 2);
        assert!(service
            .snapshot()
            .todos
            .todos
            .iter()
            .any(|todo| todo.id == "converted"));
        assert!(!service
            .snapshot()
            .todos
            .todos
            .iter()
            .any(|todo| todo.id == "other-id"));
        let notes = catch_app::companion_data::Store::open(disk.as_ref())
            .unwrap()
            .value;
        assert_eq!(notes.records[0].todo_id.as_deref(), Some("converted"));
        assert!(!directory.path().join("catch-finish-pending.json").exists());
    }
}

#[test]
fn real_process_termination_at_every_resource_persist_boundary_recovers_and_native_dispatches() {
    let probe = tempfile::tempdir().unwrap();
    file_fixture(probe.path());
    let disk = Arc::new(BoundaryDisk {
        disk: catch_storage::FileDisk::new(probe.path()).unwrap(),
        writes: Mutex::new(0),
        crash: None,
        old_reader: None,
    });
    let mut service = Service::open(disk.clone(), context("reopen")).unwrap();
    delete_source(&mut service);
    let count = *disk.writes.lock().unwrap();
    assert!(count >= 4);
    for boundary in 1..=count {
        let directory = tempfile::tempdir().unwrap();
        file_fixture(directory.path());
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "resource_crash_child"])
            .env("CATCH_RESOURCE_CRASH_ROOT", directory.path())
            .env("CATCH_RESOURCE_CRASH_BOUNDARY", boundary.to_string())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(73), "boundary {boundary}");
        // This is the same initial dispatch used by native startup, before Service opens.
        catch_storage::backup::recover_generation2(directory.path()).unwrap();
        let service = Service::open(
            Arc::new(catch_storage::FileDisk::new(directory.path()).unwrap()),
            context("reopen"),
        )
        .unwrap();
        assert!(service.snapshot().todos.todos[0].deleted_at.is_some());
        for id in ["a", "b"] {
            let effective = service.effective_resources(id).unwrap();
            assert_eq!(effective.len(), 1);
            assert_eq!(effective[0].owner, matter(id));
        }
        assert!(!directory.path().join("catch-finish-pending.json").exists());
    }
}

#[test]
#[ignore = "requires released Windows executable and no other Catch instance"]
fn released_v3_refuses_every_resource_transaction_persist_boundary_with_diagnostic() {
    let executable =
        std::env::var_os("CATCH_OLD_RELEASE_EXE").expect("set released executable path");
    let directory = tempfile::tempdir().unwrap();
    file_fixture(directory.path());
    let disk = Arc::new(BoundaryDisk {
        disk: catch_storage::FileDisk::new(directory.path()).unwrap(),
        writes: Mutex::new(0),
        crash: None,
        old_reader: Some((executable.into(), directory.path().into())),
    });
    let mut service = Service::open(disk.clone(), context("reopen")).unwrap();
    delete_source(&mut service);
    let count = *disk.writes.lock().unwrap();
    assert!(count >= 4);
    eprintln!("released v3 refused all {count} resource persist boundaries with version diagnostics and unchanged raw profile bytes");
}

#[test]
fn external_edits_unknown_or_damaged_resource_protocol_never_get_overwritten() {
    for mode in 0..4 {
        let (disk, mut service) = fixture();
        let request = Request {
            request_id: "delete-source".into(),
            expected_revision: service.snapshot().todos.revision,
            operation: UserCommand::Todos(todos::Command::Trash { id: "todo".into() }),
        };
        // Stop after publishing the validated guard, before the first file replacement.
        let probe = fixture();
        probe.0.arm(None);
        let mut probe_service = probe.1;
        probe_service
            .execute(request.clone(), context("delete-source"))
            .unwrap();
        let boundary = probe
            .0
             .0
            .lock()
            .unwrap()
            .events
            .iter()
            .position(|event| event == "write:catch-finish-pending.json")
            .unwrap();
        disk.arm(Some((boundary, true)));
        assert!(service.execute(request, context("delete-source")).is_err());
        disk.arm(None);
        match mode {
            0 => {
                disk.0
                    .lock()
                    .unwrap()
                    .files
                    .insert("todos.json".into(), b"external edits".to_vec());
            }
            1 => {
                disk.0.lock().unwrap().files.insert(
                    "catch-finish-pending.json".into(),
                    br#"{"version":3,"unknownTransaction":{}}"#.to_vec(),
                );
            }
            2 => {
                let mut m = disk.0.lock().unwrap();
                let mut guard: serde_json::Value =
                    serde_json::from_slice(&m.files["catch-finish-pending.json"]).unwrap();
                guard["resourcesTransaction"]["changes"][0]["after"] = "broken".into();
                m.files.insert(
                    "catch-finish-pending.json".into(),
                    serde_json::to_vec(&guard).unwrap(),
                );
            }
            _ => {
                disk.0.lock().unwrap().files.insert(
                    "catch-import-pending.json".into(),
                    br#"{"version":1}"#.to_vec(),
                );
            }
        }
        let original = disk.files();
        assert!(
            Service::open(disk.clone(), context("reopen")).is_err(),
            "mode {mode}"
        );
        assert_eq!(disk.files(), original, "mode {mode}");
    }
}
