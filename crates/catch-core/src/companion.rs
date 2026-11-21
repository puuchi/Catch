use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const FILE: &str = "catch-companion.json";
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Edit {
    SetDraft {
        text: String,
    },
    SaveNote {
        id: String,
        text: String,
    },
    EditRecord {
        id: String,
        text: String,
    },
    DeleteRecord {
        id: String,
    },
    RestoreRecord {
        id: String,
    },
    PutQuote {
        id: String,
        text: String,
        enabled: bool,
    },
    DeleteQuote {
        id: String,
    },
    #[serde(rename_all = "camelCase")]
    Settings {
        variant: Variant,
        quotes_enabled: bool,
        break_settings: BreakSettings,
    },
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Variant {
    #[default]
    Plant,
    Timer,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Record {
    pub id: String,
    pub text: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
    pub todo_id: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Quote {
    pub id: String,
    pub text: String,
    pub enabled: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BreakSettings {
    pub enabled: bool,
    pub after_minutes: u32,
    pub duration_minutes: u32,
}
impl Default for BreakSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            after_minutes: 50,
            duration_minutes: 5,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BreakState {
    pub target_id: String,
    pub started_at: i64,
    pub ends_at: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Document {
    pub version: u32,
    pub revision: u64,
    pub variant: Variant,
    pub draft: String,
    pub records: Vec<Record>,
    pub quotes_enabled: bool,
    pub quotes: Vec<Quote>,
    pub break_settings: BreakSettings,
    pub break_state: Option<BreakState>,
}
impl Default for Document {
    fn default() -> Self {
        Self {
            version: 1,
            revision: 0,
            variant: Variant::Plant,
            draft: String::new(),
            records: vec![],
            quotes_enabled: false,
            quotes: vec![],
            break_settings: BreakSettings::default(),
            break_state: None,
        }
    }
}
fn text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.encode_utf16().count() <= max
}
impl Document {
    pub fn edit(&mut self, edit: Edit, now: i64) -> Result<(), String> {
        match edit {
            Edit::SetDraft { text } => self.draft = text,
            Edit::SaveNote { id, text } => self.save_note(&id, &text, now)?,
            Edit::EditRecord { id, text: content } => {
                if !text(&content, 8000) {
                    return Err("记录内容不能为空或超过8000字".into());
                }
                let record = self
                    .records
                    .iter_mut()
                    .find(|r| r.id == id)
                    .ok_or("记录不存在")?;
                if record.deleted_at.is_some() {
                    return Err("请先恢复该记录".into());
                }
                record.text = content;
                record.updated_at = now;
            }
            Edit::DeleteRecord { id } => {
                let record = self
                    .records
                    .iter_mut()
                    .find(|r| r.id == id)
                    .ok_or("记录不存在")?;
                record.deleted_at = Some(now);
                record.updated_at = now;
            }
            Edit::RestoreRecord { id } => {
                let record = self
                    .records
                    .iter_mut()
                    .find(|r| r.id == id)
                    .ok_or("记录不存在")?;
                record.deleted_at = None;
                record.updated_at = now;
            }
            Edit::PutQuote {
                id,
                text: content,
                enabled,
            } => {
                if let Some(quote) = self.quotes.iter_mut().find(|q| q.id == id) {
                    quote.text = content;
                    quote.enabled = enabled;
                } else {
                    self.quotes.push(Quote {
                        id,
                        text: content,
                        enabled,
                    });
                }
            }
            Edit::DeleteQuote { id } => {
                if !self.quotes.iter().any(|q| q.id == id) {
                    return Err("语录不存在".into());
                }
                self.quotes.retain(|q| q.id != id);
            }
            Edit::Settings {
                variant,
                quotes_enabled,
                break_settings,
            } => {
                self.variant = variant;
                self.quotes_enabled = quotes_enabled;
                self.break_settings = break_settings;
            }
        }
        self.validate()
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("浮窗资料需要其他兼容版本，已停止覆盖".into());
        }
        if self.draft.encode_utf16().count() > 8000
            || self.records.len() > 100_000
            || self.quotes.len() > 1000
        {
            return Err("浮窗资料超过支持大小，原件已保留".into());
        }
        let mut ids = HashSet::new();
        for record in &self.records {
            if !text(&record.id, 200)
                || !ids.insert(&record.id)
                || !text(&record.text, 8000)
                || record.created_at < 0
                || record.updated_at < record.created_at
                || record.deleted_at.is_some_and(|at| at < record.created_at)
                || record.todo_id.as_ref().is_some_and(|id| !text(id, 200))
            {
                return Err("收集记录无效或重复，原件已保留".into());
            }
        }
        ids.clear();
        for quote in &self.quotes {
            if !text(&quote.id, 200) || !ids.insert(&quote.id) || !text(&quote.text, 2000) {
                return Err("自定义语录无效或重复，原件已保留".into());
            }
        }
        let settings = &self.break_settings;
        if !(1..=480).contains(&settings.after_minutes)
            || !(1..=120).contains(&settings.duration_minutes)
        {
            return Err("休息时长无效，原件已保留".into());
        }
        if self.break_state.as_ref().is_some_and(|state| {
            !text(&state.target_id, 200)
                || state.started_at < 0
                || state.ends_at <= state.started_at
        }) {
            return Err("休息上下文无效，原件已保留".into());
        }
        Ok(())
    }
    pub fn save_note(&mut self, id: &str, value: &str, now: i64) -> Result<(), String> {
        if !text(id, 200) || !text(value, 8000) {
            return Err("速记内容为空或超过8000字".into());
        }
        if let Some(existing) = self.records.iter().find(|record| record.id == id) {
            return if existing.text == value {
                Ok(())
            } else {
                Err("速记请求标识冲突，已保留原记录".into())
            };
        }
        self.records.push(Record {
            id: id.into(),
            text: value.into(),
            created_at: now,
            updated_at: now,
            deleted_at: None,
            todo_id: None,
        });
        if self.draft == value {
            self.draft.clear();
        }
        Ok(())
    }
}
