//! Complete byte snapshots and recoverable profile replacement. The host must
//! hold ProfileLock and stop every other profile writer throughout these calls.
use crate::{Disk, FileDisk, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub type ProfileFiles = BTreeMap<String, Vec<u8>>;
pub const MAX_BYTES: u64 = 256 * 1024 * 1024;
pub const MAX_FILES: usize = 10_000;
pub const MAX_BACKUPS: usize = 10;
pub const MAX_BACKUP_BYTES: u64 = 512 * 1024 * 1024;
const JOURNAL: &str = "catch-restore-pending.json";
const GUARD: &str = "catch-finish-pending.json";
const STAGING: &str = ".catch-staging";
const MANAGED: &[&str] = &[
    "activity-log.json",
    "todos.json",
    "archive.json",
    "catch-recurrences.json",
    "catch-growth.json",
    "catch-finish-receipts.json",
    "catch-ui-state.json",
    "catch-preferences.json",
    "catch-profile-format.json",
    "catch-companion.json",
    "catch-reminders.json",
    "catch-finish-pending.json",
    "catch-archive-pending.json",
    "catch-schedule-pending.json",
    "catch-import-pending.json",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupMetadata {
    pub reason: String,
    pub created_at: String,
    pub app_version: String,
    pub source_commit: String,
    pub profile_kind: String,
    pub format_fingerprint: String,
    pub writer_generation: u32,
    pub migration_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileEntry {
    pub name: String,
    pub bytes: u64,
    pub sha256: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: u32,
    pub id: String,
    pub metadata: BackupMetadata,
    pub integrity: String,
    pub total_bytes: u64,
    pub files: Vec<FileEntry>,
    pub missing: Vec<String>,
}
#[derive(Clone, Debug, Serialize)]
pub struct BackupInfo {
    pub path: PathBuf,
    pub manifest: Manifest,
}
pub struct VerifiedBackup {
    pub manifest: Manifest,
    pub files: ProfileFiles,
}

fn io(error: std::io::Error) -> String {
    format!("备份文件操作失败：{error}")
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn unique_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}
fn link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}
fn check_path(path: &Path) -> Result<()> {
    for ancestor in path.ancestors() {
        if ancestor.as_os_str().is_empty() {
            continue;
        }
        match fs::symlink_metadata(ancestor) {
            Ok(metadata) if link(&metadata) => {
                return Err("备份路径不允许符号链接或重解析点".into())
            }
            Ok(_) => (),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
            Err(error) => return Err(io(error)),
        }
    }
    Ok(())
}
fn name_valid(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.ends_with(['.', ' '])
        && !name.contains(['/', '\\', ':', '<', '>', '"', '|', '?', '*'])
        && !name.chars().any(char::is_control)
        && !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}
fn excluded(name: &str) -> bool {
    name.eq_ignore_ascii_case(".catch-write.lock")
        || name.eq_ignore_ascii_case("backups")
        || name.eq_ignore_ascii_case(STAGING)
        || name.eq_ignore_ascii_case(JOURNAL)
}
fn validate_map(files: &ProfileFiles) -> Result<()> {
    if files.len() > MAX_FILES {
        return Err("备份文件数量超过 10000，已停止操作".into());
    }
    let mut seen = BTreeSet::new();
    let mut total = 0u64;
    for (name, bytes) in files {
        if !name_valid(name) || excluded(name) || !seen.insert(name.to_lowercase()) {
            return Err("备份文件名越界、保留或重复".into());
        }
        total = total
            .checked_add(bytes.len() as u64)
            .ok_or("备份大小超限")?;
        if total > MAX_BYTES {
            return Err("单份备份超过 256 MiB，已停止操作".into());
        }
    }
    Ok(())
}
fn read_limited(path: &Path, maximum: u64) -> Result<Vec<u8>> {
    check_path(path)?;
    let metadata = fs::symlink_metadata(path).map_err(io)?;
    if !metadata.is_file() || link(&metadata) || metadata.len() > maximum {
        return Err("备份文件类型或大小无效".into());
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(io)?
        .take(maximum + 1)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    if bytes.len() as u64 > maximum {
        return Err("备份文件读取期间超限".into());
    }
    Ok(bytes)
}
pub fn read_profile(root: &Path) -> Result<ProfileFiles> {
    check_path(root)?;
    let mut files = ProfileFiles::new();
    let mut total = 0u64;
    for entry in fs::read_dir(root).map_err(io)? {
        let entry = entry.map_err(io)?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "备份文件名不是有效文本")?;
        let metadata = fs::symlink_metadata(entry.path()).map_err(io)?;
        if link(&metadata) {
            return Err("数据目录含重解析点，已停止备份".into());
        }
        if excluded(&name) {
            let directory =
                name.eq_ignore_ascii_case("backups") || name.eq_ignore_ascii_case(STAGING);
            if directory != metadata.is_dir() || (!directory && !metadata.is_file()) {
                return Err("保留的备份路径类型不正确".into());
            }
            continue;
        }
        if !metadata.is_file() {
            return Err("数据目录含未知子目录或非普通文件，已停止备份".into());
        }
        let bytes = read_limited(&entry.path(), MAX_BYTES.saturating_sub(total))?;
        total += bytes.len() as u64;
        files.insert(name, bytes);
        if files.len() > MAX_FILES {
            return Err("备份文件数量超过 10000".into());
        }
    }
    validate_map(&files)?;
    Ok(files)
}
fn entries(files: &ProfileFiles) -> Vec<FileEntry> {
    files
        .iter()
        .map(|(name, bytes)| FileEntry {
            name: name.clone(),
            bytes: bytes.len() as u64,
            sha256: digest(bytes),
        })
        .collect()
}
fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    check_path(path)?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(io)?;
    file.write_all(bytes).map_err(io)?;
    file.sync_all().map_err(io)
}
fn staging_bytes(path: &Path, depth: usize) -> Result<u64> {
    check_path(path)?;
    if !path.exists() {
        return Ok(0);
    }
    if depth > 4 {
        return Err("恢复暂存目录层级异常".into());
    }
    let mut bytes = 0u64;
    for entry in fs::read_dir(path).map_err(io)? {
        let entry = entry.map_err(io)?;
        let metadata = fs::symlink_metadata(entry.path()).map_err(io)?;
        if link(&metadata) {
            return Err("恢复暂存目录含重解析点".into());
        }
        let size = if metadata.is_dir() {
            staging_bytes(&entry.path(), depth + 1)?
        } else if metadata.is_file() {
            metadata.len()
        } else {
            return Err("恢复暂存文件类型异常".into());
        };
        bytes = bytes.checked_add(size).ok_or("恢复暂存大小溢出")?;
        if bytes > MAX_BACKUP_BYTES {
            return Err("恢复暂存已超过 512 MiB，请保留文件并整理后重试".into());
        }
    }
    Ok(bytes)
}
fn write_snapshot(path: &Path, files: &ProfileFiles, metadata: BackupMetadata) -> Result<Manifest> {
    validate_map(files)?;
    check_path(path)?;
    fs::create_dir(path).map_err(io)?;
    fs::create_dir(path.join("files")).map_err(io)?;
    let manifest = Manifest {
        version: 1,
        id: unique_id(),
        metadata,
        integrity: "raw-byte-snapshot".into(),
        total_bytes: files.values().map(|v| v.len() as u64).sum(),
        files: entries(files),
        missing: MANAGED
            .iter()
            .filter(|name| !files.contains_key(**name))
            .map(|name| (*name).into())
            .collect(),
    };
    for (name, bytes) in files {
        write_new(&path.join("files").join(name), bytes)?;
    }
    write_new(&path.join("manifest.json"), &crate::encode(&manifest)?)?;
    verify(path)?;
    Ok(manifest)
}
pub fn verify(path: &Path) -> Result<VerifiedBackup> {
    check_path(path)?;
    let manifest: Manifest =
        serde_json::from_slice(&read_limited(&path.join("manifest.json"), 8 * 1024 * 1024)?)
            .map_err(|e| format!("备份清单无法读取：{e}"))?;
    if manifest.version != 1
        || manifest.integrity != "raw-byte-snapshot"
        || manifest.files.len() > MAX_FILES
        || manifest.total_bytes > MAX_BYTES
    {
        return Err("备份版本、状态或大小不受支持".into());
    }
    let mut files = ProfileFiles::new();
    let declared_size = manifest.files.iter().try_fold(0u64, |sum, entry| {
        sum.checked_add(entry.bytes).ok_or("备份大小溢出")
    })?;
    if declared_size != manifest.total_bytes || declared_size > MAX_BYTES {
        return Err("备份文件大小清单不一致".into());
    }
    let mut names = BTreeSet::new();
    for entry in &manifest.files {
        if !name_valid(&entry.name)
            || excluded(&entry.name)
            || !names.insert(entry.name.to_lowercase())
        {
            return Err("备份清单含危险或重复路径".into());
        }
        let bytes = read_limited(&path.join("files").join(&entry.name), entry.bytes)?;
        if bytes.len() as u64 != entry.bytes || digest(&bytes) != entry.sha256 {
            return Err("备份内容校验失败，原数据未更改".into());
        }
        files.insert(entry.name.clone(), bytes);
    }
    validate_map(&files)?;
    if files.values().map(|bytes| bytes.len() as u64).sum::<u64>() != manifest.total_bytes {
        return Err("备份总大小校验失败".into());
    }
    check_path(&path.join("files"))?;
    let mut actual = BTreeSet::new();
    for entry in fs::read_dir(path.join("files")).map_err(io)? {
        let entry = entry.map_err(io)?;
        check_path(&entry.path())?;
        actual.insert(
            entry
                .file_name()
                .into_string()
                .map_err(|_| "备份文件名无效")?,
        );
    }
    if actual != files.keys().cloned().collect() {
        return Err("备份目录含未声明文件".into());
    }
    let missing: BTreeSet<_> = manifest.missing.iter().collect();
    if missing.len() != manifest.missing.len()
        || manifest
            .missing
            .iter()
            .any(|name| !MANAGED.contains(&name.as_str()) || files.contains_key(name))
        || MANAGED
            .iter()
            .any(|name| !files.contains_key(*name) && !missing.contains(&name.to_string()))
    {
        return Err("备份缺失文件清单不一致".into());
    }
    for entry in fs::read_dir(path).map_err(io)? {
        let entry = entry.map_err(io)?;
        if entry.file_name() != "files" && entry.file_name() != "manifest.json" {
            return Err("备份目录含未知内容".into());
        }
    }
    Ok(VerifiedBackup { manifest, files })
}
pub fn list(root: &Path) -> Result<Vec<BackupInfo>> {
    let repository = root.join("backups");
    check_path(&repository)?;
    if !repository.exists() {
        return Ok(vec![]);
    }
    let mut result = vec![];
    for entry in fs::read_dir(repository).map_err(io)? {
        let entry = entry.map_err(io)?;
        check_path(&entry.path())?;
        if entry.file_name().to_string_lossy().ends_with(".pending") {
            continue;
        }
        let verified = verify(&entry.path())?;
        result.push(BackupInfo {
            path: entry.path(),
            manifest: verified.manifest,
        });
    }
    result.sort_by(|a, b| {
        b.manifest
            .metadata
            .created_at
            .cmp(&a.manifest.metadata.created_at)
            .then_with(|| b.manifest.id.cmp(&a.manifest.id))
    });
    Ok(result)
}
pub fn create(root: &Path, metadata: BackupMetadata) -> Result<BackupInfo> {
    if root.join(JOURNAL).exists() {
        return Err("恢复尚未完成，不能创建新的备份".into());
    }
    let files = read_profile(root)?;
    let backups = list(root)?;
    let pruning = retention_plan(&backups, files.values().map(|v| v.len() as u64).sum())?;
    let repository = root.join("backups");
    check_path(&repository)?;
    fs::create_dir_all(&repository).map_err(io)?;
    let mut pending_bytes = 0u64;
    let mut pending_count = 0usize;
    for entry in fs::read_dir(&repository).map_err(io)? {
        let entry = entry.map_err(io)?;
        if entry.file_name().to_string_lossy().ends_with(".pending") {
            pending_bytes = pending_bytes
                .checked_add(staging_bytes(&entry.path(), 0)?)
                .ok_or("未完成备份大小溢出")?;
            pending_count += 1;
        }
    }
    let current_size = files.values().map(|bytes| bytes.len() as u64).sum::<u64>();
    if pending_count >= MAX_BACKUPS || pending_bytes + current_size > MAX_BACKUP_BYTES {
        return Err("未完成备份已达到容量边界，请保留并整理后重试".into());
    }
    let id = unique_id();
    let pending = repository.join(format!("{id}.pending"));
    let manifest = write_snapshot(&pending, &files, metadata)?;
    if read_profile(root)? != files {
        return Err("备份期间数据发生变化，已停止操作".into());
    }
    let path = repository.join(&manifest.id);
    fs::rename(&pending, &path).map_err(io)?;
    verify(&path)?;
    for old in pruning {
        clean_snapshot(&old)?;
    }
    Ok(BackupInfo { path, manifest })
}
fn retention_plan(backups: &[BackupInfo], new_size: u64) -> Result<Vec<PathBuf>> {
    let mut first_formats = BTreeSet::new();
    let mut protected = BTreeSet::new();
    for backup in backups.iter().rev() {
        let metadata = &backup.manifest.metadata;
        if metadata.reason == "startup"
            && first_formats.insert((
                metadata.format_fingerprint.clone(),
                metadata.writer_generation,
            ))
        {
            protected.insert(backup.path.clone());
        }
    }
    let mut count = backups.len() + 1;
    let mut bytes = new_size + backups.iter().map(|b| b.manifest.total_bytes).sum::<u64>();
    let mut pruning = vec![];
    for backup in backups.iter().rev() {
        if count <= MAX_BACKUPS && bytes <= MAX_BACKUP_BYTES {
            break;
        }
        if backup.manifest.metadata.reason != "startup" || protected.contains(&backup.path) {
            continue;
        }
        pruning.push(backup.path.clone());
        count -= 1;
        bytes -= backup.manifest.total_bytes;
    }
    if count > MAX_BACKUPS || bytes > MAX_BACKUP_BYTES {
        return Err("受保护备份已达到 10 份或 512 MiB，请先导出并整理旧备份".into());
    }
    Ok(pruning)
}
/// Export to a new directory, with the same verification as internal backups.
pub fn export(snapshot: &Path, destination: &Path) -> Result<()> {
    check_path(destination)?;
    let source = fs::canonicalize(snapshot).map_err(io)?;
    let parent = fs::canonicalize(destination.parent().ok_or("导出目录无效")?).map_err(io)?;
    let target = parent.join(destination.file_name().ok_or("导出目录无效")?);
    let prohibited = if source
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|name| name == "backups")
    {
        source.parent().and_then(Path::parent).unwrap_or(&source)
    } else {
        &source
    };
    #[cfg(windows)]
    let inside = target.to_string_lossy().to_lowercase().starts_with(
        &(prohibited
            .to_string_lossy()
            .trim_end_matches('\\')
            .to_lowercase()
            + "\\"),
    ) || target
        .to_string_lossy()
        .eq_ignore_ascii_case(&prohibited.to_string_lossy());
    #[cfg(not(windows))]
    let inside = target.starts_with(prohibited);
    if inside {
        return Err("导出目录不能位于原数据或备份目录内".into());
    }
    let backup = verify(snapshot)?;
    write_snapshot(destination, &backup.files, backup.manifest.metadata)?;
    Ok(())
}
fn managed(name: &str) -> bool {
    MANAGED.contains(&name)
        || name
            .strip_suffix(".bak")
            .is_some_and(|base| MANAGED.contains(&base))
        || name.starts_with("activity-log.json.v")
        || name.starts_with("activity-log.json.damaged-")
        || (name.starts_with("catch-import-") && name.ends_with(".json"))
}
/// Unknown current files are preserved; known files absent from the snapshot
/// are removed, so a newer receipt/rule file cannot survive an older restore.
pub fn restore_files(current: &ProfileFiles, backup: &VerifiedBackup) -> ProfileFiles {
    let mut result = backup.files.clone();
    for (name, bytes) in current {
        if !managed(name) && !result.contains_key(name) {
            result.insert(name.clone(), bytes.clone());
        }
    }
    result
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    version: u32,
    id: String,
    direction: String,
    before: Vec<FileEntry>,
    after: Vec<FileEntry>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpgradeGuard {
    version: u32,
    profile_transaction: Journal,
}
fn read_guard(root: &Path) -> Result<Option<UpgradeGuard>> {
    let Some(raw) = read_optional(root, GUARD)? else {
        return Ok(None);
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&raw) else {
        return Ok(None);
    };
    if value.get("profileTransaction").is_none() {
        return Ok(None);
    }
    let guard: UpgradeGuard =
        serde_json::from_value(value).map_err(|error| format!("升级屏障无法读取：{error}"))?;
    if guard.version != 3 || guard.profile_transaction.version != 2 {
        return Err("升级屏障版本不受支持，已停止写入".into());
    }
    Ok(Some(guard))
}
fn write_guard(disk: &FileDisk, journal: &Journal) -> Result<()> {
    disk.write_atomic(
        GUARD,
        &crate::encode(&UpgradeGuard {
            version: 3,
            profile_transaction: journal.clone(),
        })?,
    )
}
fn read_optional(root: &Path, name: &str) -> Result<Option<Vec<u8>>> {
    let path = root.join(name);
    match fs::symlink_metadata(&path) {
        Ok(_) => read_limited(&path, MAX_BYTES).map(Some),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io(error)),
    }
}
pub fn commit(root: &Path, before: &ProfileFiles, after: &ProfileFiles) -> Result<()> {
    commit_with(root, before, after, &mut || Ok(()))
}
fn commit_with(
    root: &Path,
    before: &ProfileFiles,
    after: &ProfileFiles,
    step: &mut dyn FnMut() -> Result<()>,
) -> Result<()> {
    let journal = stage_transaction(root, before, after, 1)?;
    step()?;
    let disk = FileDisk::new(root)?;
    disk.write_atomic(JOURNAL, &crate::encode(&journal)?)?;
    step()?;
    recover_with(root, step)?;
    if read_profile(root)? != *after {
        return Err("候选损坏，已完整恢复替换前数据".into());
    }
    Ok(())
}
fn stage_transaction(
    root: &Path,
    before: &ProfileFiles,
    after: &ProfileFiles,
    version: u32,
) -> Result<Journal> {
    validate_map(before)?;
    validate_map(after)?;
    if root.join(JOURNAL).exists() || read_guard(root)?.is_some() {
        return Err("存在未完成恢复，请先恢复".into());
    }
    let all_names: BTreeSet<_> = before.keys().chain(after.keys()).collect();
    let folded: BTreeSet<_> = all_names.iter().map(|name| name.to_lowercase()).collect();
    if folded.len() != all_names.len() {
        return Err("替换前后文件名存在大小写冲突".into());
    }
    if read_profile(root)? != *before {
        return Err("数据已被外部修改，已停止替换".into());
    }
    let staging = root.join(STAGING);
    check_path(&staging)?;
    fs::create_dir_all(&staging).map_err(io)?;
    let required = before
        .values()
        .chain(after.values())
        .map(|bytes| bytes.len() as u64)
        .sum::<u64>();
    if staging_bytes(&staging, 0)?
        .checked_add(required)
        .ok_or("恢复暂存大小溢出")?
        > MAX_BACKUP_BYTES
    {
        return Err("恢复暂存空间超过 512 MiB，已停止替换".into());
    }
    let id = unique_id();
    let transaction = staging.join(&id);
    fs::create_dir(&transaction).map_err(io)?;
    write_snapshot(
        &transaction.join("before"),
        before,
        BackupMetadata::default(),
    )?;
    write_snapshot(&transaction.join("after"), after, BackupMetadata::default())?;
    if read_profile(root)? != *before {
        return Err("准备替换期间数据发生变化".into());
    }
    Ok(Journal {
        version,
        id,
        direction: "forward".into(),
        before: entries(before),
        after: entries(after),
    })
}
pub fn recover(root: &Path) -> Result<bool> {
    recover_with(root, &mut || Ok(()))
}
pub fn commit_generation2(root: &Path, before: &ProfileFiles, after: &ProfileFiles) -> Result<()> {
    commit_generation2_with(root, before, after, &mut || Ok(()))
}
fn commit_generation2_with(
    root: &Path,
    before: &ProfileFiles,
    after: &ProfileFiles,
    step: &mut dyn FnMut() -> Result<()>,
) -> Result<()> {
    for (name, field, version) in [
        ("activity-log.json", "version", 3),
        ("catch-growth.json", "version", 2),
        ("catch-finish-receipts.json", "version", 3),
        ("catch-profile-format.json", "minWriterGeneration", 2),
    ] {
        let value: serde_json::Value =
            serde_json::from_slice(after.get(name).ok_or("第二代目标缺少兼容屏障")?)
                .map_err(|e| e.to_string())?;
        if value[field].as_u64() != Some(version) {
            return Err("第二代目标兼容屏障版本不正确".into());
        }
    }
    if after.contains_key(GUARD) {
        return Err("第二代候选必须先恢复全部结束事务".into());
    }
    let journal = stage_transaction(root, before, after, 2)?;
    // The released app reads this file before every other startup write. The
    // guard is itself the full recovery index, so there is no unguarded gap
    // between publishing a journal and publishing the old-reader barrier.
    let disk = FileDisk::new(root)?;
    write_guard(&disk, &journal)?;
    step()?;
    recover_generation2_with(root, step)?;
    if read_profile(root)? != *after {
        return Err("第二代候选损坏，已恢复完整原件".into());
    }
    Ok(())
}
pub fn recover_generation2(root: &Path) -> Result<bool> {
    if let Some(bytes) = read_optional(root, GUARD)? {
        if crate::resources::is_pending(&bytes)? {
            return crate::resources::recover(&FileDisk::new(root)?);
        }
    }
    recover_generation2_with(root, &mut || Ok(()))
}
fn recover_generation2_with(root: &Path, step: &mut dyn FnMut() -> Result<()>) -> Result<bool> {
    check_path(root)?;
    let guard = read_guard(root)?;
    let raw = read_optional(root, JOURNAL)?;
    let mut journal: Journal = match raw {
        Some(raw) => serde_json::from_slice(&raw).map_err(|e| format!("恢复日志无法读取：{e}"))?,
        None => match guard.as_ref() {
            Some(guard) => guard.profile_transaction.clone(),
            None => return Ok(false),
        },
    };
    if journal.version == 1 && guard.is_none() {
        return recover_with(root, step);
    }
    if journal.version != 2
        || !name_valid(&journal.id)
        || !matches!(journal.direction.as_str(), "forward" | "rollback")
    {
        return Err("未知第二代恢复日志，已停止写入".into());
    }
    let guard = guard.ok_or("第二代恢复屏障缺失，已停止写入")?;
    let mut same = guard.profile_transaction.clone();
    if same.direction == "rollback" {
        journal.direction = "rollback".into();
    }
    same.direction = journal.direction.clone();
    if same != journal {
        return Err("升级屏障与恢复日志不一致，已停止写入".into());
    }
    recover_journal(root, journal, true, step)
}
fn recover_with(root: &Path, step: &mut dyn FnMut() -> Result<()>) -> Result<bool> {
    check_path(root)?;
    if read_guard(root)?.is_some() {
        return Err("数据升级需要第二代兼容版本，已停止写入".into());
    }
    let Some(raw) = read_optional(root, JOURNAL)? else {
        return Ok(false);
    };
    let journal: Journal =
        serde_json::from_slice(&raw).map_err(|e| format!("恢复日志无法读取：{e}"))?;
    if journal.version != 1
        || !name_valid(&journal.id)
        || !matches!(journal.direction.as_str(), "forward" | "rollback")
    {
        return Err("未知或无效恢复日志，已停止写入".into());
    }
    recover_journal(root, journal, false, step)
}
fn recover_journal(
    root: &Path,
    mut journal: Journal,
    guarded: bool,
    step: &mut dyn FnMut() -> Result<()>,
) -> Result<bool> {
    let transaction = root.join(STAGING).join(&journal.id);
    let before = verify(&transaction.join("before"))?;
    if entries(&before.files) != journal.before {
        return Err("恢复日志和原像不一致".into());
    }
    let mut after_entries = BTreeMap::new();
    let mut after_names = BTreeSet::new();
    let mut size = 0u64;
    for entry in &journal.after {
        if !name_valid(&entry.name)
            || excluded(&entry.name)
            || !after_names.insert(entry.name.to_lowercase())
            || after_entries.insert(entry.name.clone(), entry).is_some()
        {
            return Err("恢复日志含无效目标路径".into());
        }
        size = size.checked_add(entry.bytes).ok_or("恢复日志大小溢出")?;
    }
    if after_entries.len() > MAX_FILES || size > MAX_BYTES {
        return Err("恢复日志大小超限".into());
    }
    let after = verify(&transaction.join("after"));
    let forward_valid = after
        .as_ref()
        .is_ok_and(|candidate| entries(&candidate.files) == journal.after);
    let names: BTreeSet<String> = before
        .files
        .keys()
        .chain(after_entries.keys())
        .cloned()
        .collect();
    for name in &names {
        if guarded && name == GUARD {
            continue;
        }
        let actual = read_optional(root, name)?;
        let matches_after = match (actual.as_deref(), after_entries.get(name)) {
            (None, None) => true,
            (Some(bytes), Some(entry)) => {
                bytes.len() as u64 == entry.bytes && digest(bytes) == entry.sha256
            }
            _ => false,
        };
        if actual.as_ref() != before.files.get(name) && !matches_after {
            return Err("恢复期间数据被外部修改，已停止覆盖并保留副本".into());
        }
    }
    // Unknown additions during interruption cannot silently become part of
    // either complete state; the host must resolve them before recovery.
    if read_profile(root)?
        .keys()
        .any(|name| !names.contains(name) && !(guarded && name == GUARD))
    {
        return Err("恢复期间出现新文件，已停止覆盖".into());
    }
    let disk = FileDisk::new(root)?;
    if !forward_valid && journal.direction == "forward" {
        journal.direction = "rollback".into();
        if !guarded {
            disk.write_atomic(JOURNAL, &crate::encode(&journal)?)?;
        }
    }
    if guarded {
        write_guard(&disk, &journal)?;
        step()?;
        disk.write_atomic(JOURNAL, &crate::encode(&journal)?)?;
        step()?;
    }
    let desired = if journal.direction == "rollback" {
        &before.files
    } else {
        &after.as_ref().map_err(|e| e.clone())?.files
    };
    for name in names {
        if guarded && name == GUARD {
            continue;
        }
        let actual = read_optional(root, &name)?;
        if actual.as_ref() == desired.get(&name) {
            continue;
        }
        let matches_after = match (actual.as_deref(), after_entries.get(&name)) {
            (None, None) => true,
            (Some(bytes), Some(entry)) => {
                bytes.len() as u64 == entry.bytes && digest(bytes) == entry.sha256
            }
            _ => false,
        };
        if actual.as_ref() != before.files.get(&name) && !matches_after {
            return Err("恢复写入前数据发生变化，已停止覆盖".into());
        }
        step()?;
        if guarded {
            let guard = read_guard(root)?.ok_or("升级屏障在写入前丢失")?;
            if guard.profile_transaction != journal {
                return Err("升级屏障在写入前被外部修改".into());
            }
        }
        match desired.get(&name) {
            Some(bytes) => disk.write_atomic(&name, bytes)?,
            None => disk.remove(&name)?,
        }
        step()?;
    }
    let mut actual = read_profile(root)?;
    let mut expected = desired.clone();
    if guarded {
        actual.remove(GUARD);
        expected.remove(GUARD);
    }
    if actual != expected {
        return Err("恢复提交后校验失败，已保留恢复日志".into());
    }
    step()?;
    disk.remove(JOURNAL)?;
    if guarded {
        step()?;
        match desired.get(GUARD) {
            Some(bytes) => disk.write_atomic(GUARD, bytes)?,
            None => disk.remove(GUARD)?,
        }
        step()?;
    }
    if forward_valid {
        // Cleanup uses only verified names and empty-directory removal. A
        // concurrent unexpected file is preserved rather than recursively deleted.
        let _ = clean_transaction(&transaction);
    }
    Ok(true)
}
fn clean_transaction(transaction: &Path) -> Result<()> {
    for side in ["before", "after"] {
        let path = transaction.join(side);
        clean_snapshot(&path)?;
    }
    fs::remove_dir(transaction).map_err(io)
}
fn clean_snapshot(path: &Path) -> Result<()> {
    let verified = verify(path)?;
    for name in verified.files.keys() {
        let file = path.join("files").join(name);
        check_path(&file)?;
        fs::remove_file(file).map_err(io)?;
    }
    fs::remove_dir(path.join("files")).map_err(io)?;
    check_path(&path.join("manifest.json"))?;
    fs::remove_file(path.join("manifest.json")).map_err(io)?;
    fs::remove_dir(path).map_err(io)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn generation2_fixture() -> (tempfile::TempDir, ProfileFiles, ProfileFiles) {
        let (directory, mut before, mut after) = fixture();
        before.insert(
            GUARD.into(),
            br#"{"version":2,"synthetic":"old pending"}"#.to_vec(),
        );
        fs::write(directory.path().join(GUARD), &before[GUARD]).unwrap();
        for (name, body) in [
            ("activity-log.json", br#"{"version":3}"#.as_slice()),
            ("catch-growth.json", br#"{"version":2}"#.as_slice()),
            ("catch-finish-receipts.json", br#"{"version":3}"#.as_slice()),
            (
                "catch-profile-format.json",
                br#"{"version":1,"minWriterGeneration":2}"#.as_slice(),
            ),
        ] {
            after.insert(name.into(), body.to_vec());
        }
        (directory, before, after)
    }
    fn interrupt_generation2(
        root: &Path,
        before: &ProfileFiles,
        after: &ProfileFiles,
        boundary: usize,
    ) {
        let mut index = 0;
        assert!(commit_generation2_with(root, before, after, &mut || {
            index += 1;
            if index == boundary {
                Err("interrupted".into())
            } else {
                Ok(())
            }
        })
        .is_err());
    }
    #[test]
    fn generation2_every_boundary_recovers_and_generation1_refuses_active_guard() {
        let (directory, before, after) = generation2_fixture();
        let mut count = 0;
        commit_generation2_with(directory.path(), &before, &after, &mut || {
            count += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(read_profile(directory.path()).unwrap(), after);
        for boundary in 1..=count {
            let (directory, before, after) = generation2_fixture();
            interrupt_generation2(directory.path(), &before, &after, boundary);
            let active = read_guard(directory.path()).unwrap().is_some();
            if active {
                let original = read_profile(directory.path()).unwrap();
                assert!(recover(directory.path()).is_err(), "boundary {boundary}");
                assert_eq!(read_profile(directory.path()).unwrap(), original);
            }
            assert_eq!(recover_generation2(directory.path()).unwrap(), active);
            assert_eq!(
                read_profile(directory.path()).unwrap(),
                after,
                "boundary {boundary}"
            );
            assert!(!recover_generation2(directory.path()).unwrap());
        }
    }
    #[test]
    fn generation2_corrupt_candidate_restores_original_pending_and_resumes_rollback() {
        let (directory, before, after) = generation2_fixture();
        interrupt_generation2(directory.path(), &before, &after, 5);
        let journal = read_guard(directory.path())
            .unwrap()
            .unwrap()
            .profile_transaction;
        fs::write(
            directory
                .path()
                .join(STAGING)
                .join(&journal.id)
                .join("after/files/todos.json"),
            b"corrupt",
        )
        .unwrap();
        assert!(recover_generation2_with(directory.path(), &mut || Err(
            "rollback interrupted".into()
        ))
        .is_err());
        assert_eq!(
            read_guard(directory.path())
                .unwrap()
                .unwrap()
                .profile_transaction
                .direction,
            "rollback"
        );
        recover_generation2(directory.path()).unwrap();
        assert_eq!(read_profile(directory.path()).unwrap(), before);
        assert!(directory.path().join(STAGING).join(journal.id).exists());
    }
    #[test]
    fn generation2_rollback_survives_every_boundary_and_corrupt_original_is_untouched() {
        fn damaged() -> (tempfile::TempDir, ProfileFiles) {
            let (directory, before, after) = generation2_fixture();
            interrupt_generation2(directory.path(), &before, &after, 7);
            let journal = read_guard(directory.path())
                .unwrap()
                .unwrap()
                .profile_transaction;
            fs::write(
                directory
                    .path()
                    .join(STAGING)
                    .join(journal.id)
                    .join("after/files/todos.json"),
                b"corrupt",
            )
            .unwrap();
            (directory, before)
        }
        let (directory, before) = damaged();
        let mut count = 0;
        recover_generation2_with(directory.path(), &mut || {
            count += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(read_profile(directory.path()).unwrap(), before);
        for boundary in 1..=count {
            let (directory, before) = damaged();
            let mut index = 0;
            assert!(recover_generation2_with(directory.path(), &mut || {
                index += 1;
                if index == boundary {
                    Err("interrupted rollback".into())
                } else {
                    Ok(())
                }
            })
            .is_err());
            recover_generation2(directory.path()).unwrap();
            assert_eq!(
                read_profile(directory.path()).unwrap(),
                before,
                "rollback boundary {boundary}"
            );
        }
        let (directory, _) = damaged();
        let journal = read_guard(directory.path())
            .unwrap()
            .unwrap()
            .profile_transaction;
        fs::write(
            directory
                .path()
                .join(STAGING)
                .join(journal.id)
                .join("before/files/todos.json"),
            b"corrupt",
        )
        .unwrap();
        let original = read_profile(directory.path()).unwrap();
        assert!(recover_generation2(directory.path()).is_err());
        assert_eq!(read_profile(directory.path()).unwrap(), original);
    }
    #[test]
    fn generation2_external_changes_missing_guard_and_mismatched_index_stop_without_writes() {
        for scenario in 0..4 {
            let (directory, before, after) = generation2_fixture();
            interrupt_generation2(directory.path(), &before, &after, 3);
            match scenario {
                0 => fs::write(directory.path().join("todos.json"), b"external").unwrap(),
                1 => fs::write(directory.path().join("external.txt"), b"external").unwrap(),
                2 => fs::remove_file(directory.path().join(GUARD)).unwrap(),
                _ => {
                    let mut guard = read_guard(directory.path()).unwrap().unwrap();
                    guard.profile_transaction.id = "different".into();
                    fs::write(
                        directory.path().join(GUARD),
                        serde_json::to_vec(&guard).unwrap(),
                    )
                    .unwrap();
                }
            }
            let original = read_profile(directory.path()).unwrap();
            assert!(
                recover_generation2(directory.path()).is_err(),
                "scenario {scenario}"
            );
            assert_eq!(read_profile(directory.path()).unwrap(), original);
        }
    }
    #[test]
    fn generation2_crash_child() {
        let Some(path) = std::env::var_os("CATCH_GENERATION2_CRASH_ROOT") else {
            return;
        };
        let boundary: usize = std::env::var("CATCH_GENERATION2_CRASH_BOUNDARY")
            .unwrap()
            .parse()
            .unwrap();
        let (_unused, before, after) = generation2_fixture();
        let mut index = 0;
        commit_generation2_with(Path::new(&path), &before, &after, &mut || {
            index += 1;
            if index == boundary {
                std::process::exit(73);
            }
            Ok(())
        })
        .unwrap();
    }
    #[test]
    fn generation2_terminated_process_recovers_every_boundary() {
        let (directory, before, after) = generation2_fixture();
        let mut count = 0;
        commit_generation2_with(directory.path(), &before, &after, &mut || {
            count += 1;
            Ok(())
        })
        .unwrap();
        for boundary in 1..=count {
            let (directory, _, after) = generation2_fixture();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "backup::tests::generation2_crash_child"])
                .env("CATCH_GENERATION2_CRASH_ROOT", directory.path())
                .env("CATCH_GENERATION2_CRASH_BOUNDARY", boundary.to_string())
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(73), "boundary {boundary}");
            recover_generation2(directory.path()).unwrap();
            assert_eq!(
                read_profile(directory.path()).unwrap(),
                after,
                "boundary {boundary}"
            );
        }
    }
    #[test]
    #[ignore = "requires an isolated released Windows executable via CATCH_OLD_RELEASE_EXE"]
    fn released_v3_refuses_every_generation2_boundary_without_changing_profile() {
        let executable =
            std::env::var_os("CATCH_OLD_RELEASE_EXE").expect("set old executable path");
        let directory = tempfile::tempdir().unwrap();
        let mut before = ProfileFiles::new();
        macro_rules! sample {
            ($($name:literal),+ $(,)?) => { $(before.insert($name.into(), include_bytes!(concat!("../../catch-app/tests/fixtures/v3-profile/profile/", $name)).to_vec());)+ };
        }
        sample!(
            "activity-log.json",
            "archive.json",
            "catch-finish-receipts.json",
            "catch-growth.json",
            "catch-preferences.json",
            "catch-recurrences.json",
            "catch-ui-state.json",
            "todos.json",
            "synthetic-extra.txt"
        );
        let control = tempfile::tempdir().unwrap();
        for (name, bytes) in &before {
            fs::write(control.path().join(name), bytes).unwrap();
        }
        let mut positive = std::process::Command::new(&executable)
            .env("CATCH_DATA_DIR", control.path())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let start = std::time::Instant::now();
        let observed = loop {
            if positive.try_wait().unwrap().is_some() {
                break false;
            }
            let changed = fs::read(control.path().join("activity-log.json")).ok();
            if changed
                .as_ref()
                .is_some_and(|bytes| bytes != &before["activity-log.json"])
            {
                let value: serde_json::Value =
                    serde_json::from_slice(changed.as_ref().unwrap()).unwrap();
                if value["activities"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|row| row["id"] == "matter-running" && row["status"] == "paused")
                {
                    break true;
                }
            }
            if start.elapsed() > std::time::Duration::from_secs(15) {
                break false;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        if positive.try_wait().unwrap().is_none() {
            positive.kill().unwrap();
        }
        let output = positive.wait_with_output().unwrap();
        assert!(
            observed,
            "gen1 positive control did not read/recover the sample: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        eprintln!("released v3 gen1 positive control read the sample and paused its running matter; owned process then control-terminated");
        let mut after = before.clone();
        for (name, version) in [
            ("activity-log.json", 3),
            ("catch-growth.json", 2),
            ("catch-finish-receipts.json", 3),
        ] {
            let mut value: serde_json::Value = serde_json::from_slice(&after[name]).unwrap();
            value["version"] = version.into();
            after.insert(name.into(), serde_json::to_vec(&value).unwrap());
        }
        after.insert(
            "catch-profile-format.json".into(),
            br#"{"version":1,"minWriterGeneration":2}"#.to_vec(),
        );
        for (name, bytes) in &before {
            fs::write(directory.path().join(name), bytes).unwrap();
        }
        let mut boundaries = 0;
        commit_generation2_with(directory.path(), &before, &after, &mut || {
            boundaries += 1;
            let original = read_profile(directory.path()).unwrap();
            let mut child = std::process::Command::new(&executable)
                .env("CATCH_DATA_DIR", directory.path())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn().unwrap();
            let start = std::time::Instant::now();
            let status = loop {
                if let Some(status) = child.try_wait().unwrap() { break status; }
                if start.elapsed() > std::time::Duration::from_secs(10) {
                    child.kill().unwrap();
                    child.wait().unwrap();
                    panic!("old executable did not refuse boundary {boundaries}");
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            };
            let output = child.wait_with_output().unwrap();
            let diagnostic = String::from_utf8_lossy(&output.stderr);
            assert!(!status.success(), "boundary {boundaries}: exit 0 may indicate another Catch instance; refusal unverified");
            assert!(diagnostic.contains("结束恢复日志无效") || diagnostic.contains("无法识别结束回执版本"), "boundary {boundaries}: missing version refusal diagnostic: {diagnostic}");
            assert_eq!(read_profile(directory.path()).unwrap(), original, "old executable wrote boundary {boundaries}");
            Ok(())
        }).unwrap();
        assert_eq!(read_profile(directory.path()).unwrap(), after);
        eprintln!(
            "released v3 refused {boundaries} active/final boundaries with unchanged profile bytes"
        );
    }
    fn files(values: &[(&str, &[u8])]) -> ProfileFiles {
        values
            .iter()
            .map(|(name, bytes)| ((*name).into(), bytes.to_vec()))
            .collect()
    }
    fn fixture() -> (tempfile::TempDir, ProfileFiles, ProfileFiles) {
        let directory = tempfile::tempdir().unwrap();
        let before = files(&[("todos.json", b"old"), ("archive.json", b"remove")]);
        let after = files(&[("todos.json", b"new"), ("catch-growth.json", b"added")]);
        for (name, bytes) in &before {
            fs::write(directory.path().join(name), bytes).unwrap();
        }
        (directory, before, after)
    }
    #[test]
    fn errors_at_every_transaction_boundary_recover_to_one_complete_state() {
        let (directory, before, after) = fixture();
        let mut count = 0;
        commit_with(directory.path(), &before, &after, &mut || {
            count += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(read_profile(directory.path()).unwrap(), after);
        for boundary in 1..=count {
            let (directory, before, after) = fixture();
            let mut index = 0;
            let result = commit_with(directory.path(), &before, &after, &mut || {
                index += 1;
                if index == boundary {
                    Err("injected interruption".into())
                } else {
                    Ok(())
                }
            });
            assert!(result.is_err(), "boundary {boundary}");
            let has_log = directory.path().join(JOURNAL).exists();
            assert_eq!(recover(directory.path()).unwrap(), has_log);
            assert!(!recover(directory.path()).unwrap());
            assert_eq!(
                read_profile(directory.path()).unwrap(),
                if has_log { after } else { before }
            );
        }
    }
    fn interrupt_after_first_file(directory: &Path, before: &ProfileFiles, after: &ProfileFiles) {
        let mut index = 0;
        assert!(commit_with(directory, before, after, &mut || {
            index += 1;
            if index == 4 {
                Err("interrupted".into())
            } else {
                Ok(())
            }
        })
        .is_err());
    }
    #[test]
    fn third_content_and_new_untracked_files_never_get_overwritten() {
        for extra in [false, true] {
            let (directory, before, after) = fixture();
            interrupt_after_first_file(directory.path(), &before, &after);
            let changed = if extra { "external.txt" } else { "todos.json" };
            fs::write(directory.path().join(changed), b"external edit").unwrap();
            let actual = read_profile(directory.path()).unwrap();
            assert!(recover(directory.path()).is_err());
            assert_eq!(read_profile(directory.path()).unwrap(), actual);
            assert!(directory.path().join(JOURNAL).exists());
        }
    }
    #[test]
    fn corrupt_candidate_rolls_back_complete_original_and_can_resume_rollback() {
        let (directory, before, after) = fixture();
        interrupt_after_first_file(directory.path(), &before, &after);
        let journal: Journal =
            serde_json::from_slice(&fs::read(directory.path().join(JOURNAL)).unwrap()).unwrap();
        fs::write(
            directory
                .path()
                .join(STAGING)
                .join(&journal.id)
                .join("after/files/todos.json"),
            b"corrupt",
        )
        .unwrap();
        let mut index = 0;
        assert!(recover_with(directory.path(), &mut || {
            index += 1;
            if index == 2 {
                Err("rollback interrupted".into())
            } else {
                Ok(())
            }
        })
        .is_err());
        let saved: Journal =
            serde_json::from_slice(&fs::read(directory.path().join(JOURNAL)).unwrap()).unwrap();
        assert_eq!(saved.direction, "rollback");
        assert!(recover(directory.path()).unwrap());
        assert_eq!(read_profile(directory.path()).unwrap(), before);
        assert!(directory.path().join(STAGING).join(journal.id).exists());
    }
    #[test]
    fn corrupt_original_prevents_any_recovery_writes() {
        let (directory, before, after) = fixture();
        interrupt_after_first_file(directory.path(), &before, &after);
        let journal: Journal =
            serde_json::from_slice(&fs::read(directory.path().join(JOURNAL)).unwrap()).unwrap();
        fs::write(
            directory
                .path()
                .join(STAGING)
                .join(journal.id)
                .join("before/files/todos.json"),
            b"corrupt",
        )
        .unwrap();
        let actual = read_profile(directory.path()).unwrap();
        assert!(recover(directory.path()).is_err());
        assert_eq!(read_profile(directory.path()).unwrap(), actual);
    }
    #[test]
    fn unknown_journal_version_or_escaping_transaction_id_is_rejected() {
        for (version, id) in [(99, "id"), (1, "../outside"), (1, "CON")] {
            let (directory, _, _) = fixture();
            fs::write(
                directory.path().join(JOURNAL),
                serde_json::to_vec(&Journal {
                    version,
                    id: id.into(),
                    direction: "forward".into(),
                    before: vec![],
                    after: vec![],
                })
                .unwrap(),
            )
            .unwrap();
            let actual = read_profile(directory.path()).unwrap();
            assert!(recover(directory.path()).is_err());
            assert_eq!(read_profile(directory.path()).unwrap(), actual);
        }
    }
    #[test]
    fn crash_child() {
        let Some(path) = std::env::var_os("CATCH_BACKUP_CRASH_ROOT") else {
            return;
        };
        let boundary: usize = std::env::var("CATCH_BACKUP_CRASH_BOUNDARY")
            .unwrap()
            .parse()
            .unwrap();
        let before = files(&[("todos.json", b"old"), ("archive.json", b"remove")]);
        let after = files(&[("todos.json", b"new"), ("catch-growth.json", b"added")]);
        let mut index = 0;
        commit_with(Path::new(&path), &before, &after, &mut || {
            index += 1;
            if index == boundary {
                std::process::exit(73);
            }
            Ok(())
        })
        .unwrap();
    }
    #[test]
    fn terminated_process_recovers_at_every_persisted_boundary() {
        let (directory, before, after) = fixture();
        let mut count = 0;
        commit_with(directory.path(), &before, &after, &mut || {
            count += 1;
            Ok(())
        })
        .unwrap();
        for boundary in 1..=count {
            let (directory, before, after) = fixture();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "backup::tests::crash_child"])
                .env("CATCH_BACKUP_CRASH_ROOT", directory.path())
                .env("CATCH_BACKUP_CRASH_BOUNDARY", boundary.to_string())
                .output()
                .unwrap();
            assert_eq!(output.status.code(), Some(73), "boundary {boundary}");
            let has_log = directory.path().join(JOURNAL).exists();
            recover(directory.path()).unwrap();
            assert_eq!(
                read_profile(directory.path()).unwrap(),
                if has_log { after } else { before }
            );
        }
    }
    #[test]
    #[cfg(windows)]
    fn windows_junction_is_rejected_without_reading_or_changing_its_target() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("profile");
        let outside = directory.path().join("outside");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("original.txt"), b"external original").unwrap();
        let junction = root.join("linked");
        let output = std::process::Command::new("cmd.exe")
            .args(["/C", "mklink", "/J"])
            .arg(&junction)
            .arg(&outside)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "junction creation failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let refused =
            read_profile(&root).is_err() && create(&root, BackupMetadata::default()).is_err();
        let original = fs::read(outside.join("original.txt")).unwrap();
        fs::remove_dir(&junction).unwrap();
        assert!(refused);
        assert_eq!(original, b"external original");
        assert!(outside.join("original.txt").exists());
    }
}
