use super::Preferences;
use catch_storage::Disk;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

const FILE: &str = "catch-preferences.json";

pub(super) fn deserialize_ui_scale<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<u16, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(value
        .as_u64()
        .and_then(|value| u16::try_from(value).ok())
        .filter(|value| super::valid_ui_scale(*value))
        .unwrap_or(super::DEFAULT_UI_SCALE))
}

pub(super) fn requested_ui_scale(value: &Value, current: u16) -> Result<u16, String> {
    let Some(value) = value.get("uiScale") else {
        return Ok(current);
    };
    value
        .as_u64()
        .and_then(|value| u16::try_from(value).ok())
        .filter(|value| super::valid_ui_scale(*value))
        .ok_or_else(|| "界面大小无效".into())
}

pub(super) fn load(disk: &dyn Disk) -> Result<Preferences, String> {
    let Some(bytes) = disk.read(FILE)? else {
        let preferences = Preferences::default();
        save(disk, &preferences)?;
        return Ok(preferences);
    };
    let original: Preferences = serde_json::from_slice(&bytes)
        .map_err(|error| format!("窗口设置读取失败，原文件已保留：{error}"))?;
    let reset_transparency = original.transparency != 0;
    let preferences = original.validated();
    if reset_transparency {
        save(disk, &preferences)?;
    }
    Ok(preferences)
}

pub(super) fn save(disk: &dyn Disk, preferences: &Preferences) -> Result<(), String> {
    let mut next = preferences.clone();
    next.transparency = 0;
    if !super::valid_ui_scale(next.ui_scale) {
        next.ui_scale = super::DEFAULT_UI_SCALE;
    }
    disk.write_atomic(
        FILE,
        &serde_json::to_vec(&next).map_err(|error| error.to_string())?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MemoryDisk {
        bytes: Mutex<Option<Vec<u8>>>,
        fail_write: bool,
    }
    impl Disk for MemoryDisk {
        fn read(&self, _: &str) -> Result<Option<Vec<u8>>, String> {
            Ok(self.bytes.lock().unwrap().clone())
        }
        fn write_atomic(&self, _: &str, bytes: &[u8]) -> Result<(), String> {
            if self.fail_write {
                return Err("注入保存失败".into());
            }
            *self.bytes.lock().unwrap() = Some(bytes.to_vec());
            Ok(())
        }
        fn remove(&self, _: &str) -> Result<(), String> {
            unreachable!()
        }
    }
    fn legacy(fail_write: bool) -> MemoryDisk {
        MemoryDisk {
            bytes: Mutex::new(Some(br#"{"transparency":45,"pinned":false,"width":480,"height":640,"main_position":{"x":100,"y":200},"bubble_position":{"x":300,"y":400}}"#.to_vec())),
            fail_write,
        }
    }
    #[test]
    fn new_and_old_profiles_are_opaque_and_persisted_without_losing_other_settings() {
        let fresh = MemoryDisk::default();
        assert_eq!(load(&fresh).unwrap().transparency, 0);
        assert!(fresh.bytes.lock().unwrap().is_some());
        let disk = legacy(false);
        let loaded = load(&disk).unwrap();
        assert_eq!(loaded.transparency, 0);
        assert!(!loaded.pinned);
        assert_eq!((loaded.width, loaded.height), (480., 640.));
        assert_eq!(
            loaded.main_position.unwrap(),
            tauri::PhysicalPosition::new(100, 200)
        );
        assert_eq!(
            loaded.bubble_position.unwrap(),
            tauri::PhysicalPosition::new(300, 400)
        );
        assert_eq!(load(&disk).unwrap().transparency, 0);
        let stored: Preferences =
            serde_json::from_slice(disk.bytes.lock().unwrap().as_ref().unwrap()).unwrap();
        assert_eq!(stored.transparency, 0);
        save(
            &disk,
            &Preferences {
                transparency: 100,
                ..loaded
            },
        )
        .unwrap();
        let saved: Preferences =
            serde_json::from_slice(disk.bytes.lock().unwrap().as_ref().unwrap()).unwrap();
        assert_eq!(saved.transparency, 0);
        assert_eq!(load(&disk).unwrap().transparency, 0);
    }
    #[test]
    fn malformed_preferences_and_failed_normalization_keep_original_bytes() {
        for disk in [
            MemoryDisk {
                bytes: Mutex::new(Some(b"{broken".to_vec())),
                fail_write: false,
            },
            legacy(true),
        ] {
            let before = disk.bytes.lock().unwrap().clone();
            assert!(load(&disk).is_err());
            assert_eq!(*disk.bytes.lock().unwrap(), before);
        }
    }
    #[test]
    fn old_and_unknown_scale_preferences_load_without_rewriting_originals() {
        for field in [
            "",
            ",\"uiScale\":null",
            ",\"uiScale\":-1",
            ",\"uiScale\":999999",
            ",\"uiScale\":\"large\"",
        ] {
            let bytes = format!("{{\"transparency\":0,\"pinned\":false,\"width\":480{field}}}")
                .into_bytes();
            let disk = MemoryDisk {
                bytes: Mutex::new(Some(bytes.clone())),
                fail_write: true,
            };
            let loaded = load(&disk).unwrap();
            assert_eq!(loaded.ui_scale, super::super::DEFAULT_UI_SCALE);
            assert_eq!(loaded.width, 480.);
            assert!(!loaded.pinned);
            assert_eq!(disk.bytes.lock().unwrap().as_ref(), Some(&bytes));
        }
    }
    #[test]
    fn scale_is_additive_roundtrips_and_rejects_invalid_explicit_updates() {
        let disk = MemoryDisk::default();
        for scale in [100, 115, 130, 150] {
            let preferences = Preferences {
                ui_scale: scale,
                ..Preferences::default()
            };
            save(&disk, &preferences).unwrap();
            assert_eq!(load(&disk).unwrap().ui_scale, scale);
            let json: Value =
                serde_json::from_slice(disk.bytes.lock().unwrap().as_ref().unwrap()).unwrap();
            assert_eq!(json["uiScale"], scale);
        }
        assert_eq!(
            requested_ui_scale(&serde_json::json!({}), 130).unwrap(),
            130
        );
        for value in [
            Value::Null,
            serde_json::json!("115"),
            serde_json::json!(0),
            serde_json::json!(-1),
            serde_json::json!(1.15),
            serde_json::json!(120),
        ] {
            assert!(requested_ui_scale(&serde_json::json!({"uiScale":value}), 100).is_err());
        }
        let failed = MemoryDisk {
            bytes: Mutex::new(disk.bytes.lock().unwrap().clone()),
            fail_write: true,
        };
        let before = failed.bytes.lock().unwrap().clone();
        assert!(save(
            &failed,
            &Preferences {
                ui_scale: 100,
                ..Preferences::default()
            }
        )
        .is_err());
        assert_eq!(*failed.bytes.lock().unwrap(), before);
    }
}
