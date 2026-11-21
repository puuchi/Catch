use catch_app::reminders::{Action, Engine, Reminder};
use chrono::{Local, NaiveDate, TimeZone};
use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

pub struct Reminders(Mutex<Runtime>);
pub fn open_panel(app: &AppHandle) {
    if let Some(state) = app.try_state::<Reminders>() {
        if let Ok(mut runtime) = state.0.lock() {
            runtime.pending_open = Some(String::new());
        }
    }
    super::expand(app);
}
struct Runtime {
    engine: Option<Engine>,
    error: Option<String>,
    pending_open: Option<String>,
    last: String,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    enabled: bool,
    date_minute: u16,
    pending: Vec<Reminder>,
    error: Option<String>,
    open_todo_id: Option<String>,
}
impl Runtime {
    fn view(&self, desktop: &super::Desktop) -> View {
        let snapshot = desktop.service.snapshot();
        View {
            enabled: snapshot.tracking.version >= 3,
            date_minute: self.engine.as_ref().map_or(540, Engine::date_minute),
            pending: self
                .engine
                .as_ref()
                .map_or_else(Vec::new, |engine| engine.pending(&snapshot.todos.todos)),
            error: self.error.clone(),
            open_todo_id: self.pending_open.clone(),
        }
    }
}
pub fn install(app: &AppHandle) -> Result<(), String> {
    let desktop = app.state::<super::Runtime>();
    let desktop = desktop.lock().map_err(|error| error.to_string())?;
    // Generation one remains byte compatible and never creates the new sidecar.
    let enabled = desktop.service.snapshot().tracking.version >= 3;
    let result = enabled
        .then(|| Engine::open(desktop.disk.clone()))
        .transpose();
    let (engine, error) = match result {
        Ok(engine) => (engine, None),
        Err(error) => (None, Some(error)),
    };
    app.manage(Reminders(Mutex::new(Runtime {
        engine,
        error,
        pending_open: None,
        last: String::new(),
    })));
    Ok(())
}
pub fn reload(app: &AppHandle) -> Result<(), String> {
    let desktop = app.state::<super::Runtime>();
    let desktop = desktop.lock().map_err(|error| error.to_string())?;
    let state = app.state::<Reminders>();
    let mut state = state.0.lock().map_err(|error| error.to_string())?;
    let engine = if desktop.service.snapshot().tracking.version >= 3 {
        Some(Engine::open(desktop.disk.clone())?)
    } else {
        None
    };
    state.engine = engine;
    state.error = None;
    state.pending_open = None;
    state.last.clear();
    Ok(())
}
fn date_deadline(date: &str, minute: u16) -> Result<i64, String> {
    let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").map_err(|_| "截止日期无效")?;
    // At a DST gap use the first valid later minute; repeated times use the first occurrence.
    for candidate in u32::from(minute)..1440 {
        let local = date
            .and_hms_opt(candidate / 60, candidate % 60, 0)
            .ok_or("截止时间无效")?;
        if let Some(value) = Local.from_local_datetime(&local).earliest() {
            return Ok(value.timestamp_millis());
        }
    }
    Err("当地时区中不存在截止提醒时间".into())
}
pub fn tick(app: &AppHandle) -> Result<(), String> {
    let desktop = app.state::<super::Runtime>();
    let desktop = desktop.lock().map_err(|error| error.to_string())?;
    if desktop.maintenance {
        return Ok(());
    }
    let todos = desktop.service.snapshot().todos.todos;
    let state = app.state::<Reminders>();
    let mut state = state.0.lock().map_err(|error| error.to_string())?;
    if let Some(engine) = state.engine.as_mut() {
        match engine.poll(&todos, super::clock::now(), date_deadline) {
            Ok(due) if !due.is_empty() => {
                let error = notify(app, &due).err();
                if let Err(error) = engine.delivery(&due, error) {
                    state.error = Some(error);
                }
            }
            Ok(_) => {}
            Err(error) => state.error = Some(error),
        }
    }
    let view = state.view(&desktop);
    let encoded = serde_json::to_string(&view).map_err(|error| error.to_string())?;
    let changed = encoded != state.last;
    if changed {
        state.last = encoded;
    }
    // Native menu updates may marshal to the UI thread; do not hold application locks.
    drop(state);
    drop(desktop);
    if changed {
        let fallback =
            view.error.is_some() || view.pending.iter().any(|notice| !notice.system_confirmed);
        super::tray::reminders(app, view.pending.len(), fallback);
        app.emit("catch:reminders", view)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}
#[tauri::command]
pub fn reminder_state(
    window: WebviewWindow,
    desktop: State<'_, super::Runtime>,
    state: State<'_, Reminders>,
    generation: u64,
) -> Result<View, String> {
    let desktop = desktop.lock().map_err(|error| error.to_string())?;
    super::ensure(&window, &desktop, generation)?;
    let state = state.0.lock().map_err(|error| error.to_string())?;
    Ok(state.view(&desktop))
}
#[tauri::command]
pub fn reminder_settings(
    window: WebviewWindow,
    desktop: State<'_, super::Runtime>,
    state: State<'_, Reminders>,
    generation: u64,
    date_minute: u16,
) -> Result<View, String> {
    let desktop = desktop.lock().map_err(|error| error.to_string())?;
    super::ensure(&window, &desktop, generation)?;
    let mut state = state.0.lock().map_err(|error| error.to_string())?;
    state
        .engine
        .as_mut()
        .ok_or("提醒未启用，请检查数据升级或存储错误")?
        .set_date_minute(date_minute)?;
    Ok(state.view(&desktop))
}
#[tauri::command]
pub fn reminder_action(
    window: WebviewWindow,
    desktop: State<'_, super::Runtime>,
    state: State<'_, Reminders>,
    generation: u64,
    todo_id: String,
    deadline: String,
    action: String,
) -> Result<View, String> {
    let desktop = desktop.lock().map_err(|error| error.to_string())?;
    super::ensure(&window, &desktop, generation)?;
    let todos = desktop.service.snapshot().todos.todos;
    let mut state = state.0.lock().map_err(|error| error.to_string())?;
    if action == "opened" {
        if state.pending_open.as_deref() == Some(&todo_id) {
            state.pending_open = None;
        }
        return Ok(state.view(&desktop));
    }
    let engine = state.engine.as_mut().ok_or("提醒未启用，请检查存储错误")?;
    engine.ensure_live(&todos, &todo_id, &deadline)?;
    match action.as_str() {
        "open" => state.pending_open = Some(todo_id),
        "dismiss" => engine.action(
            &todos,
            &todo_id,
            &deadline,
            Action::Dismiss,
            super::clock::now(),
        )?,
        "10" | "30" | "60" => engine.action(
            &todos,
            &todo_id,
            &deadline,
            Action::Snooze(action.parse().map_err(|_| "稍后时间无效")?),
            super::clock::now(),
        )?,
        _ => return Err("提醒操作无效".into()),
    }
    Ok(state.view(&desktop))
}
fn xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
#[cfg(windows)]
fn notify(app: &AppHandle, due: &[Reminder]) -> Result<(), String> {
    use windows::{
        core::HSTRING,
        Data::Xml::Dom::XmlDocument,
        Foundation::TypedEventHandler,
        UI::Notifications::{NotificationSetting, ToastNotification, ToastNotificationManager},
    };
    let first = due.first().ok_or("没有到期提醒")?;
    let body = if due.len() == 1 {
        first.title.clone()
    } else {
        format!(
            "{} 等 {} 项待办已到期，点击打开 Catch 查看",
            first.title,
            due.len()
        )
    };
    let doc = XmlDocument::new().map_err(|error| error.to_string())?;
    doc.LoadXml(&HSTRING::from(format!("<toast><visual><binding template=\"ToastGeneric\"><text>Catch 截止提醒</text><text>{}</text></binding></visual></toast>", xml(&body)))).map_err(|error| error.to_string())?;
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from("Catch"))
        .map_err(|error| error.to_string())?;
    if notifier.Setting().map_err(|error| error.to_string())? != NotificationSetting::Enabled {
        return Err("系统通知被禁用；请在 Catch 主界面查看截止提醒".into());
    }
    let toast =
        ToastNotification::CreateToastNotification(&doc).map_err(|error| error.to_string())?;
    let handle = app.clone();
    let id = first.todo_id.clone();
    let deadline = first.deadline.clone();
    toast
        .Activated(&TypedEventHandler::new(move |_, _| {
            let mut should_open = false;
            let desktop = handle.state::<super::Runtime>();
            if let Ok(desktop) = desktop.lock() {
                let state = handle.state::<Reminders>();
                if let Ok(mut state) = state.0.lock() {
                    let todos = desktop.service.snapshot().todos.todos;
                    if state
                        .engine
                        .as_ref()
                        .is_some_and(|engine| engine.ensure_live(&todos, &id, &deadline).is_ok())
                    {
                        state.pending_open = Some(id.clone());
                        should_open = true;
                    }
                };
            }
            if should_open {
                let open_handle = handle.clone();
                let _ = handle.run_on_main_thread(move || super::expand(&open_handle));
            }
            Ok(())
        }))
        .map_err(|error| error.to_string())?;
    notifier.Show(&toast).map_err(|error| error.to_string())
}
#[cfg(not(windows))]
fn notify(_app: &AppHandle, _due: &[Reminder]) -> Result<(), String> {
    Err("此环境无法发送系统通知；请在 Catch 主界面查看截止提醒".into())
}
