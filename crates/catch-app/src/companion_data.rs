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
    fn orphan_backup_blocks_empty_initialization() {
        let disk = Memory::default();
        disk.write_atomic("catch-companion.json.bak", b"orphan")
            .unwrap();
        assert!(Store::open(&disk).is_err());
        assert!(disk.read(FILE).unwrap().is_none());
        assert_eq!(
            disk.read("catch-companion.json.bak").unwrap().unwrap(),
            b"orphan"
        );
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

    fn save_and_reopen(disk: &dyn Disk, store: &mut Store, next: Document) {
        let mut expected = serde_json::to_value(&next).unwrap();
        expected["revision"] = (store.value.revision + 1).into();
        store.save(disk, next).unwrap();
        *store = Store::open(disk).unwrap();
        assert_eq!(serde_json::to_value(&store.value).unwrap(), expected);
    }

    #[test]
    fn quotes_settings_and_active_rest_survive_file_reopen_without_coupling_switches() {
        let directory = tempfile::tempdir().unwrap();
        let disk = catch_storage::FileDisk::new(directory.path()).unwrap();
        let mut store = Store::open(&disk).unwrap();
        let mut next = store.value.clone();
        next.draft = "  unfinished note\nkeep exact whitespace  ".into();
        for (id, content, enabled) in [
            ("a", " first quote\nsecond line ", true),
            ("b", "other quote", false),
        ] {
            next.edit(
                Edit::PutQuote {
                    id: id.into(),
                    text: content.into(),
                    enabled,
                },
                100,
            )
            .unwrap();
        }
        save_and_reopen(&disk, &mut store, next);
        assert_eq!(store.value.quotes.len(), 2);
        assert_eq!(store.value.quotes[0].text, " first quote\nsecond line ");
        assert!(store.value.quotes[0].enabled);
        assert!(!store.value.quotes[1].enabled);

        for (id, content, enabled) in [
            ("a", "updated exact quote", false),
            ("b", "other quote", true),
        ] {
            let mut next = store.value.clone();
            next.edit(
                Edit::PutQuote {
                    id: id.into(),
                    text: content.into(),
                    enabled,
                },
                200,
            )
            .unwrap();
            save_and_reopen(&disk, &mut store, next);
        }
        assert_eq!(store.value.quotes.len(), 2);
        assert_eq!(store.value.quotes[0].text, "updated exact quote");
        assert!(!store.value.quotes[0].enabled);
        assert!(store.value.quotes[1].enabled);
        let mut next = store.value.clone();
        next.edit(Edit::DeleteQuote { id: "a".into() }, 300)
            .unwrap();
        save_and_reopen(&disk, &mut store, next);
        assert_eq!(store.value.quotes.len(), 1);
        assert_eq!(store.value.quotes[0].id, "b");

        for (variant, quotes_enabled) in [
            (Variant::Timer, false),
            (Variant::Timer, true),
            (Variant::Plant, true),
            (Variant::Plant, false),
        ] {
            let mut next = store.value.clone();
            next.edit(
                Edit::Settings {
                    variant: variant.clone(),
                    quotes_enabled,
                    break_settings: BreakSettings {
                        enabled: true,
                        after_minutes: 25,
                        duration_minutes: 7,
                    },
                },
                400,
            )
            .unwrap();
            save_and_reopen(&disk, &mut store, next);
            assert_eq!(store.value.variant, variant);
            assert_eq!(store.value.quotes_enabled, quotes_enabled);
            assert!(store.value.quotes[0].enabled);
            assert_eq!(
                store.value.draft,
                "  unfinished note\nkeep exact whitespace  "
            );
            assert!(store.value.break_settings.enabled);
            assert_eq!(store.value.break_settings.after_minutes, 25);
            assert_eq!(store.value.break_settings.duration_minutes, 7);
        }
        let mut next = store.value.clone();
        next.break_state = Some(BreakState {
            target_id: "original-matter".into(),
            started_at: 1000,
            ends_at: 421_000,
        });
        save_and_reopen(&disk, &mut store, next);
        let rest = store.value.break_state.as_ref().unwrap();
        assert_eq!(rest.target_id, "original-matter");
        assert_eq!((rest.started_at, rest.ends_at), (1000, 421_000));
        let mut next = store.value.clone();
        next.break_state = None;
        save_and_reopen(&disk, &mut store, next);
        assert!(store.value.break_state.is_none());
    }

    #[test]
    fn invalid_rest_candidates_and_future_document_preserve_existing_file_and_backup() {
        let directory = tempfile::tempdir().unwrap();
        let disk = catch_storage::FileDisk::new(directory.path()).unwrap();
        let mut store = Store::open(&disk).unwrap();
        let mut next = store.value.clone();
        next.draft = "retained draft".into();
        save_and_reopen(&disk, &mut store, next);
        let next = store.value.clone();
        save_and_reopen(&disk, &mut store, next);
        let primary = disk.read(FILE).unwrap();
        let backup = disk.read("catch-companion.json.bak").unwrap();
        let original = serde_json::to_value(&store.value).unwrap();
        for (after, duration) in [(0, 5), (481, 5), (25, 0), (25, 121)] {
            let mut invalid = store.value.clone();
            invalid.break_settings = BreakSettings {
                enabled: false,
                after_minutes: after,
                duration_minutes: duration,
            };
            assert!(store.save(&disk, invalid).is_err());
            assert_eq!(disk.read(FILE).unwrap(), primary);
            assert_eq!(disk.read("catch-companion.json.bak").unwrap(), backup);
            assert_eq!(
                serde_json::to_value(&Store::open(&disk).unwrap().value).unwrap(),
                original
            );
        }
        let mut invalid = store.value.clone();
        invalid.break_state = Some(BreakState {
            target_id: "original-matter".into(),
            started_at: 1000,
            ends_at: 1000,
        });
        assert!(store.save(&disk, invalid).is_err());
        assert_eq!(disk.read(FILE).unwrap(), primary);
        assert_eq!(disk.read("catch-companion.json.bak").unwrap(), backup);
        let mut future = original;
        future["version"] = 2.into();
        let future_bytes = serde_json::to_vec(&future).unwrap();
        disk.write_atomic(FILE, &future_bytes).unwrap();
        assert!(Store::open(&disk).is_err());
        assert_eq!(disk.read(FILE).unwrap().unwrap(), future_bytes);
        assert_eq!(disk.read("catch-companion.json.bak").unwrap(), backup);
    }
}
