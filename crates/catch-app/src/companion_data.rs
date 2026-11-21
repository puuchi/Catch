pub use catch_core::companion::*;
use catch_storage::Disk;
pub fn validate_raw(bytes: &[u8]) -> Result<(), String> {
    parse(bytes)?.validate()
}
fn parse(bytes: &[u8]) -> Result<Document, String> {
    serde_json::from_slice(bytes).map_err(|error| format!("浮窗资料无法读取，原件已保留：{error}"))
}
pub struct Store {
    pub value: Document,
    expected: Option<Vec<u8>>,
}
impl Store {
    pub fn open(disk: &dyn Disk) -> Result<Self, String> {
        let expected = disk.read(FILE)?;
        if expected.is_none() && disk.read("catch-companion.json.bak")?.is_some() {
            return Err("收集资料主文件缺失但备份存在，已停止初始化；请恢复完整备份".into());
        }
        let value = expected
            .as_deref()
            .map(parse)
            .transpose()?
            .unwrap_or_default();
        value.validate()?;
        Ok(Self { value, expected })
    }
    pub fn save(&mut self, disk: &dyn Disk, mut next: Document) -> Result<(), String> {
        if disk.read(FILE)? != self.expected {
            return Err("浮窗资料被外部修改，已停止覆盖".into());
        }
        next.revision = self
            .value
            .revision
            .checked_add(1)
            .ok_or("浮窗资料版本超出范围")?;
        next.validate()?;
        let bytes = serde_json::to_vec(&next).map_err(|error| error.to_string())?;
        if let Some(previous) = &self.expected {
            disk.write_atomic("catch-companion.json.bak", previous)?;
        }
        disk.write_atomic(FILE, &bytes)?;
        self.expected = Some(bytes);
        self.value = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    };
    #[derive(Default)]
    struct Memory {
        files: Mutex<std::collections::BTreeMap<String, Vec<u8>>>,
        fail: AtomicBool,
    }
    impl Disk for Memory {
        fn read(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
            Ok(self.files.lock().unwrap().get(name).cloned())
        }
        fn write_atomic(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
            if self.fail.load(Ordering::SeqCst) && name == FILE {
                return Err("injected".into());
            }
            self.files.lock().unwrap().insert(name.into(), bytes.into());
            Ok(())
        }
        fn remove(&self, name: &str) -> Result<(), String> {
            self.files.lock().unwrap().remove(name);
            Ok(())
        }
    }
    #[test]
    fn orphan_backup_blocks_empty_initialization(){
        let disk=Memory::default();disk.write_atomic("catch-companion.json.bak",b"orphan").unwrap();
        assert!(Store::open(&disk).is_err());assert!(disk.read(FILE).unwrap().is_none());
        assert_eq!(disk.read("catch-companion.json.bak").unwrap().unwrap(),b"orphan");
    }
    #[test]
    fn corrupt_future_and_unknown_fields_never_become_empty_data() {
        let disk = Memory::default();
        for bytes in [
            b"{".to_vec(),
            serde_json::to_vec(&serde_json::json!({"version":2})).unwrap(),
            {
                let mut value = serde_json::to_value(Document::default()).unwrap();
                value["futureSemantics"] = true.into();
                serde_json::to_vec(&value).unwrap()
            },
        ] {
            disk.write_atomic(FILE, &bytes).unwrap();
            assert!(Store::open(&disk).is_err());
            assert_eq!(disk.read(FILE).unwrap().unwrap(), bytes);
        }
    }
    #[test]
    fn note_retries_are_idempotent_and_failure_or_external_edit_preserves_draft() {
        let disk = Memory::default();
        let mut store = Store::open(&disk).unwrap();
        let mut draft = store.value.clone();
        draft.draft = "exact draft".into();
        store.save(&disk, draft).unwrap();
        let original = disk.read(FILE).unwrap().unwrap();
        let mut next = store.value.clone();
        next.save_note("id", "exact draft", 100).unwrap();
        next.save_note("id", "exact draft", 100).unwrap();
        assert_eq!(next.records.len(), 1);
        disk.fail.store(true, Ordering::SeqCst);
        assert!(store.save(&disk, next.clone()).is_err());
        assert_eq!(store.value.draft, "exact draft");
        assert_eq!(disk.read(FILE).unwrap().unwrap(), original);
        disk.fail.store(false, Ordering::SeqCst);
        store.save(&disk, next).unwrap();
        assert_eq!(
            disk.read("catch-companion.json.bak").unwrap().unwrap(),
            original
        );
        assert!(store.value.draft.is_empty());
        disk.write_atomic(FILE, b"external").unwrap();
        assert!(store.save(&disk, store.value.clone()).is_err());
        assert_eq!(disk.read(FILE).unwrap().unwrap(), b"external");
    }
}
