//! Durable reminder identities are independent of renderer and system-notification lifetimes.
use catch_core::{
    todos::{validate_deadline, Todo},
    tracking::timestamp,
};
use catch_storage::Disk;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::Arc};

const FILE: &str = "catch-reminders.json";
const BACKUP: &str = "catch-reminders.json.bak";
type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Notice {
    pub todo_id: String,
    pub deadline: String,
    pub delivered_at: i64,
    pub snooze_until: Option<i64>,
    pub dismissed: bool,
    pub system_confirmed: bool,
    pub notification_error: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Document {
    pub version: u32,
    pub date_minute: u16,
    pub notices: Vec<Notice>,
}
impl Default for Document {
    fn default() -> Self {
        Self {
            version: 1,
            date_minute: 9 * 60,
            notices: vec![],
        }
    }
}
impl Document {
    fn validate(&self) -> Result<()> {
        if self.version != 1 {
            return Err("无法识别截止提醒版本，原件已保留".into());
        }
        if self.date_minute >= 1440 || self.notices.len() > 10_000 {
            return Err("截止提醒设置或记录数量无效".into());
        }
        let mut keys = HashSet::new();
        for notice in &self.notices {
            validate_deadline(&notice.deadline)?;
            if notice.todo_id.is_empty()
                || notice.todo_id.encode_utf16().count() > 200
                || !keys.insert((&notice.todo_id, &notice.deadline))
                || notice
                    .notification_error
                    .as_ref()
                    .is_some_and(|error| error.encode_utf16().count() > 2000)
                || notice
                    .snooze_until
                    .is_some_and(|until| until < notice.delivered_at)
            {
                return Err("截止提醒记录无效或重复，原件已保留".into());
            }
        }
        Ok(())
    }
}
pub fn validate_file(bytes: &[u8]) -> Result<()> {
    let document: Document = serde_json::from_slice(bytes)
        .map_err(|error| format!("截止提醒无法读取，原件已保留：{error}"))?;
    document.validate()
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub todo_id: String,
    pub deadline: String,
    pub title: String,
    pub delivered_at: i64,
    pub system_confirmed: bool,
    pub notification_error: Option<String>,
}
#[derive(Clone, Copy)]
pub enum Action {
    Dismiss,
    Snooze(u16),
}
fn live<'a>(todos: &'a [Todo], id: &str, deadline: &str) -> Option<&'a Todo> {
    todos.iter().find(|todo| {
        todo.id == id
            && !todo.done
            && todo.deleted_at.is_none()
            && todo.deadline.as_deref() == Some(deadline)
    })
}
pub struct Engine {
    disk: Arc<dyn Disk>,
    document: Document,
    expected: Option<Vec<u8>>,
    blocked: bool,
}
impl Engine {
    pub fn open(disk: Arc<dyn Disk>) -> Result<Self> {
        let expected = disk.read(FILE)?;
        let document = match &expected {
            Some(bytes) => {
                validate_file(bytes)?;
                serde_json::from_slice(bytes).map_err(|error| error.to_string())?
            }
            None => {
                if disk.read(BACKUP)?.is_some() {
                    return Err("截止提醒主文件缺失但备份存在，请先恢复文件".into());
                }
                Document::default()
            }
        };
        Ok(Self {
            disk,
            document,
            expected,
            blocked: false,
        })
    }
    pub fn date_minute(&self) -> u16 {
        self.document.date_minute
    }
    pub fn is_blocked(&self) -> bool {
        self.blocked
    }
    fn save(&mut self, candidate: Document) -> Result<()> {
        if self.blocked {
            return Err("截止提醒存储需要恢复，请检查文件并重启".into());
        }
        candidate.validate()?;
        if candidate == self.document {
            return Ok(());
        }
        if self.disk.read(FILE)? != self.expected {
            self.blocked = true;
            return Err("截止提醒文件被外部修改，已停止覆盖".into());
        }
        let encoded = serde_json::to_vec(&candidate).map_err(|error| error.to_string())?;
        if let Some(before) = &self.expected {
            self.disk.write_atomic(BACKUP, before)?;
        }
        if let Err(error) = self.disk.write_atomic(FILE, &encoded) {
            if self.disk.read(FILE).ok() != Some(self.expected.clone()) {
                self.blocked = true;
            }
            return Err(error);
        }
        self.document = candidate;
        self.expected = Some(encoded);
        Ok(())
    }
    pub fn set_date_minute(&mut self, minute: u16) -> Result<()> {
        let mut candidate = self.document.clone();
        candidate.date_minute = minute;
        self.save(candidate)
    }
    pub fn pending(&self, todos: &[Todo]) -> Vec<Reminder> {
        self.document
            .notices
            .iter()
            .filter(|notice| !notice.dismissed && notice.snooze_until.is_none())
            .filter_map(|notice| {
                live(todos, &notice.todo_id, &notice.deadline).map(|todo| Reminder {
                    todo_id: todo.id.clone(),
                    deadline: notice.deadline.clone(),
                    title: todo.text.clone(),
                    delivered_at: notice.delivered_at,
                    system_confirmed: notice.system_confirmed,
                    notification_error: notice.notification_error.clone(),
                })
            })
            .collect()
    }
    /// The host resolves date-only deadlines in its local timezone, including DST.
    /// All newly due notices are committed together before one system summary is sent.
    pub fn poll(
        &mut self,
        todos: &[Todo],
        now: i64,
        resolve_date: impl Fn(&str, u16) -> Result<i64>,
    ) -> Result<Vec<Reminder>> {
        if self.blocked {
            return Err("截止提醒存储需要恢复，请重启".into());
        }
        let mut candidate = self.document.clone();
        candidate
            .notices
            .retain(|notice| live(todos, &notice.todo_id, &notice.deadline).is_some());
        let mut due = HashSet::new();
        for notice in &mut candidate.notices {
            if notice.snooze_until.is_some_and(|until| now >= until) {
                notice.snooze_until = None;
                notice.delivered_at = now;
                notice.system_confirmed = false;
                notice.notification_error = None;
                due.insert((notice.todo_id.clone(), notice.deadline.clone()));
            }
        }
        for todo in todos
            .iter()
            .filter(|todo| !todo.done && todo.deleted_at.is_none())
        {
            let Some(deadline) = &todo.deadline else {
                continue;
            };
            validate_deadline(deadline)?;
            if candidate
                .notices
                .iter()
                .any(|notice| notice.todo_id == todo.id && notice.deadline == *deadline)
            {
                continue;
            }
            let due_at = if deadline.len() == 10 {
                resolve_date(deadline, candidate.date_minute)?
            } else {
                timestamp(deadline)?
            };
            if now < due_at {
                continue;
            }
            due.insert((todo.id.clone(), deadline.clone()));
            candidate.notices.push(Notice {
                todo_id: todo.id.clone(),
                deadline: deadline.clone(),
                delivered_at: now,
                snooze_until: None,
                dismissed: false,
                system_confirmed: false,
                notification_error: None,
            });
        }
        self.save(candidate)?;
        Ok(self
            .pending(todos)
            .into_iter()
            .filter(|reminder| due.contains(&(reminder.todo_id.clone(), reminder.deadline.clone())))
            .collect())
    }
    pub fn delivery(&mut self, reminders: &[Reminder], error: Option<String>) -> Result<()> {
        let mut candidate = self.document.clone();
        for notice in &mut candidate.notices {
            if reminders.iter().any(|reminder| {
                reminder.todo_id == notice.todo_id
                    && reminder.deadline == notice.deadline
                    && reminder.delivered_at == notice.delivered_at
            }) {
                notice.system_confirmed = error.is_none();
                notice.notification_error = error.clone();
            }
        }
        self.save(candidate)
    }
    pub fn ensure_live(&self, todos: &[Todo], id: &str, deadline: &str) -> Result<()> {
        if live(todos, id, deadline).is_none() {
            return Err("待办已完成、删除或截止已修改，这条提醒已失效".into());
        }
        if !self
            .document
            .notices
            .iter()
            .any(|notice| notice.todo_id == id && notice.deadline == deadline)
        {
            return Err("提醒已变化，请重新核对".into());
        }
        Ok(())
    }
    pub fn action(
        &mut self,
        todos: &[Todo],
        id: &str,
        deadline: &str,
        action: Action,
        now: i64,
    ) -> Result<()> {
        self.ensure_live(todos, id, deadline)?;
        let mut candidate = self.document.clone();
        let notice = candidate
            .notices
            .iter_mut()
            .find(|notice| notice.todo_id == id && notice.deadline == deadline)
            .unwrap();
        match action {
            Action::Dismiss => {
                notice.dismissed = true;
                notice.snooze_until = None;
            }
            Action::Snooze(minutes) => {
                if ![10, 30, 60].contains(&minutes) {
                    return Err("稍后提醒仅支持10、30、60分钟".into());
                }
                notice.snooze_until = Some(
                    now.checked_add(i64::from(minutes) * 60_000)
                        .ok_or("提醒时间超出范围")?,
                );
                notice.dismissed = false;
            }
        }
        self.save(candidate)
    }
}
