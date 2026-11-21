use super::*;
use catch_storage::backup::{self, BackupInfo, BackupMetadata, ProfileFiles};
use std::path::Path;

fn metadata(reason: &str, isolated: bool) -> Result<BackupMetadata, String> {
    Ok(BackupMetadata {
        reason: reason.into(),
        created_at: catch_core::tracking::iso(clock::now())?,
        app_version: env!("CARGO_PKG_VERSION").into(),
        source_commit: option_env!("CATCH_SOURCE_COMMIT")
            .unwrap_or("local-uncommitted")
            .into(),
        profile_kind: if isolated { "isolated" } else { "production" }.into(),
        format_fingerprint: "activity:1,2/session:1;recurrence,growth,ui:1;receipts:legacy,2"
            .into(),
        writer_generation: 1,
        migration_id: None,
    })
}
fn summary(info: &BackupInfo) -> Value {
    json!({"id":info.manifest.id,"createdAt":info.manifest.metadata.created_at,"reason":info.manifest.metadata.reason})
}
fn candidate(files: ProfileFiles, now: i64, day: &str, id: &str) -> Result<ProfileFiles, String> {
    let mut result = catch_app::profile::prepare(
        files,
        Context {
            now,
            local_day: day,
            new_id: id,
        },
    )?;
    // Check preferences before committing any recovered business files.
    let preferences: Preferences = result
        .get("catch-preferences.json")
        .map(|bytes| serde_json::from_slice(bytes))
        .transpose()
        .map_err(|error| format!("窗口设置无法读取，原件已保留：{error}"))?
        .unwrap_or_default();
    if !result.contains_key("catch-preferences.json") || preferences.transparency != 0 {
        result.insert(
            "catch-preferences.json".into(),
            serde_json::to_vec(&preferences.validated()).map_err(|e| e.to_string())?,
        );
    }
    Ok(result)
}
pub(super) fn startup(
    directory: &Path,
    isolated: bool,
    now: i64,
    day: &str,
    id: &str,
) -> Result<(), String> {
    let original = backup::read_profile(directory)?;
    if let Some(marker) = original.get("catch-profile-format.json") {
        catch_app::profile::preflight(
            &[("catch-profile-format.json".into(), marker.clone())].into(),
        )?;
    }
    backup::recover(directory)?;
    let before = backup::read_profile(directory)?;
    catch_app::profile::preflight(&before)?;
    let after = candidate(before.clone(), now, day, id)?;
    if before != after {
        backup::create(directory, metadata("startup", isolated)?)?;
        backup::commit(directory, &before, &after)?;
    }
    Ok(())
}
fn protected_backup(desktop: &mut Desktop, reason: &str) -> Result<BackupInfo, String> {
    desktop
        .service
        .interrupt(clock::now(), "backup")
        .map_err(|e| e.message)?;
    preferences::save(desktop.disk.as_ref(), &desktop.preferences)?;
    let files = backup::read_profile(&desktop.directory)?;
    let now = clock::now();
    candidate(
        files,
        now,
        &clock::day(now),
        &uuid::Uuid::new_v4().to_string(),
    )?;
    backup::create(&desktop.directory, metadata(reason, desktop.isolated)?)
}
#[tauri::command]
pub(super) async fn backup_status(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Runtime>();
        let desktop = state.lock().map_err(|_| "状态锁失败")?;
        ensure(&window, &desktop, generation)?;
        let latest = backup::list(&desktop.directory)?.into_iter().max_by(|a,b| a.manifest.metadata.created_at.cmp(&b.manifest.metadata.created_at));
        Ok(json!({"directory":desktop.directory,"isolated":desktop.isolated,"latest":latest.as_ref().map(summary)}))
    }).await.map_err(|e| e.to_string())?
}
#[tauri::command]
pub(super) async fn create_backup(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let result = (|| {
            let state = app.state::<Runtime>();
            let mut desktop = state.lock().map_err(|_| "状态锁失败")?;
            ensure(&window, &desktop, generation)?;
            protected_backup(&mut desktop, "manual").map(|info| summary(&info))
        })();
        emit_state(&app);
        native::redraw(&app);
        result
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub(super) async fn export_backup(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        {
            let state = app.state::<Runtime>();
            let desktop = state.lock().map_err(|_| "状态锁失败")?;
            ensure(&window, &desktop, generation)?;
        }
        let Some(parent) = rfd::FileDialog::new()
            .set_parent(&window)
            .set_title("选择备份导出位置")
            .pick_folder()
        else {
            return Ok(None);
        };
        let parent = std::fs::canonicalize(parent).map_err(|e| e.to_string())?;
        let result = (|| {
            let state = app.state::<Runtime>();
            let mut desktop = state.lock().map_err(|_| "状态锁失败")?;
            ensure(&window, &desktop, generation)?;
            if parent.starts_with(&desktop.directory) {
                return Err("请导出到数据目录以外的位置".into());
            }
            let info = protected_backup(&mut desktop, "manual")?;
            let destination = parent.join(format!("Catch-backup-{}", info.manifest.id));
            if destination.starts_with(&desktop.directory) {
                return Err("请导出到数据目录以外的位置".into());
            }
            backup::export(&info.path, &destination)?;
            Ok(Some(destination.to_string_lossy().into_owned()))
        })();
        emit_state(&app);
        native::redraw(&app);
        result
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub(super) async fn restore_backup(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        { let state=app.state::<Runtime>(); let desktop=state.lock().map_err(|_|"状态锁失败")?; ensure(&window,&desktop,generation)?; }
        let Some(source)=rfd::FileDialog::new().set_parent(&window).set_title("选择含 manifest.json 的 Catch 备份目录").pick_folder() else { return Ok(false); };
        let verified=backup::verify(&source)?;
        if verified.manifest.metadata.writer_generation != 1 {
            return Err("备份需要其他数据版本，请使用兼容版本恢复".into());
        }
        let now=clock::now();
        let day=clock::day(now);
        let id=uuid::Uuid::new_v4().to_string();
        let restored=candidate(verified.files.clone(),now,&day,&id)?;
        let description=format!("备份时间：{}\n文件：{} 个\n将整套覆盖当前记录、设置和草稿，先完整备份当前数据。\n不恢复关联资料的原文件；恢复后计时保持暂停。",verified.manifest.metadata.created_at,verified.manifest.files.len());
        if rfd::MessageDialog::new().set_parent(&window).set_title("恢复 Catch 备份")
            .set_description(description).set_buttons(rfd::MessageButtons::OkCancel).show()!=rfd::MessageDialogResult::Ok { return Ok(false); }
        let result: Result<bool, String>=(|| {
            let state=app.state::<Runtime>(); let mut desktop=state.lock().map_err(|_|"状态锁失败")?;
            ensure(&window,&desktop,generation)?;
            protected_backup(&mut desktop,"before-restore")?;
            let before=backup::read_profile(&desktop.directory)?;
            let mut target=backup::restore_files(&before,&verified);
            // Preserve unrelated current files, but use the fully validated recovered candidate.
            for name in verified.files.keys() { target.remove(name); }
            target.extend(restored);
            desktop.maintenance=true;
            backup::commit(&desktop.directory,&before,&target)?;
            desktop.service=Service::open(desktop.disk.clone(),Context{now,local_day:&day,new_id:&id}).map_err(|e|e.message)?;
            desktop.view.reload_after_restore()?;
            desktop.view.begin_open()?.ok_or("恢复后的窗口状态无效")?;
            desktop.preferences=preferences::load(desktop.disk.as_ref())?;
            desktop.day=day;
            desktop.minimum_size=None;
            desktop.hwnd=window.hwnd().map_err(|e|e.to_string())?.0 as isize;
            desktop.maintenance=false;
            Ok(desktop.preferences.pinned)
        })();
        let pinned=match result { Ok(pinned)=>pinned, Err(error)=>{ emit_state(&app); return Err(format!("恢复未完成：{error}。请退出并重新启动以安全恢复，勿手动混搭文件。")); } };
        // Keep the HWND; destroying and immediately rebuilding races Tauri label removal.
        if let Err(error)=window.set_always_on_top(pinned).and_then(|_|window.reload()) {
            if let Ok(mut desktop)=app.state::<Runtime>().lock(){desktop.maintenance=true;}
            return Err(format!("数据已恢复，界面重新载入失败：{error}。请退出后重启。"));
        }
        native::redraw(&app); Ok(true)
    }).await.map_err(|e| e.to_string())?
}
#[tauri::command]
pub(super) async fn open_data_directory(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let directory = {
            let state = app.state::<Runtime>();
            let desktop = state.lock().map_err(|_| "状态锁失败")?;
            ensure(&window, &desktop, generation)?;
            desktop.directory.clone()
        };
        native::open(&directory.to_string_lossy())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn startup_failure_preserves_every_original_file() {
        for (name, body) in [
            ("catch-preferences.json", b"broken".as_slice()),
            ("catch-growth.json", br#"{"version":99}"#.as_slice()),
            ("activity-log.json", br#"{"version":99}"#.as_slice()),
        ] {
            let dir = tempfile::tempdir().unwrap();
            fs::write(dir.path().join(name), body).unwrap();
            fs::write(dir.path().join("synthetic.txt"), b"keep bytes").unwrap();
            let before = backup::read_profile(dir.path()).unwrap();
            assert!(startup(
                dir.path(),
                true,
                1_700_000_000_000,
                "2023-11-14",
                "startup-test"
            )
            .is_err());
            assert_eq!(backup::read_profile(dir.path()).unwrap(), before);
            assert!(!dir.path().join("backups").exists());
        }
    }
    #[test]
    fn startup_backs_up_before_preference_upgrade_and_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let original = br#"{"transparency":45,"pinned":false,"width":400,"height":600}"#;
        fs::write(dir.path().join("catch-preferences.json"), original).unwrap();
        fs::write(dir.path().join("synthetic.txt"), b"keep bytes").unwrap();
        let now = 1_700_000_000_000;
        startup(dir.path(), true, now, "2023-11-14", "startup-test").unwrap();
        let backups = backup::list(dir.path()).unwrap();
        assert_eq!(backups.len(), 1);
        assert_eq!(
            backup::verify(&backups[0].path).unwrap().files["catch-preferences.json"],
            original
        );
        let current = backup::read_profile(dir.path()).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&current["catch-preferences.json"]).unwrap()
                ["transparency"],
            0
        );
        startup(dir.path(), true, now, "2023-11-14", "startup-repeat").unwrap();
        assert_eq!(backup::read_profile(dir.path()).unwrap(), current);
        assert_eq!(backup::list(dir.path()).unwrap().len(), 1);
    }
}
