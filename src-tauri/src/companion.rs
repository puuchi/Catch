use catch_app::companion_data::{Document, Edit, Store};
use catch_app::{Context, Request, UserCommand};
use catch_core::tracking::{Command, Status};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, WebviewWindowBuilder};

pub struct Companion(Mutex<Runtime>);
static OPENING: AtomicBool = AtomicBool::new(false);
static HOVERING: AtomicBool = AtomicBool::new(false);
pub fn acceptance_mode() -> Option<String> {
    std::env::var_os("CATCH_DATA_DIR")?;
    std::env::var("CATCH_ACCEPTANCE_COMPANION_MODE")
        .ok()
        .filter(|mode| matches!(mode.as_str(), "note" | "tasks" | "view"))
}
pub fn hover(app: &AppHandle) {
    if HOVERING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(230));
        if super::native::hovered(&app) {
            open(&app, "view");
        }
        HOVERING.store(false, Ordering::SeqCst);
    });
}
struct Runtime {
    store: Result<Store, String>,
    generation: u64,
    hwnd: isize,
    anchor: tauri::PhysicalPosition<i32>,
    edge: String,
    mode: String,
    break_due: Option<BreakDue>,
    last_break_event: Option<String>,
}
pub fn install(app: &AppHandle) -> Result<(), String> {
    let desktop = app.state::<super::Runtime>();
    let desktop = desktop.lock().map_err(|_| "状态锁失败")?;
    let store = Store::open(desktop.disk.as_ref());
    app.manage(Companion(Mutex::new(Runtime {
        store,
        generation: 0,
        hwnd: 0,
        anchor: tauri::PhysicalPosition::new(0, 0),
        edge: "br".into(),
        mode: "view".into(),
        break_due: None,
        last_break_event: None,
    })));
    Ok(())
}
pub fn reload(app: &AppHandle) -> Result<(), String> {
    close(app);
    let desktop = app.state::<super::Runtime>();
    let desktop = desktop.lock().map_err(|_| "状态锁失败")?;
    let state = app.state::<Companion>();
    let mut state = state.0.lock().map_err(|_| "浮窗状态锁失败")?;
    state.store = Store::open(desktop.disk.as_ref());
    state.break_due = None;
    state.store.as_ref().map(|_| ()).map_err(Clone::clone)
}
fn authorize(
    window: &WebviewWindow,
    desktop: &super::Desktop,
    state: &Runtime,
    generation: u64,
) -> Result<(), String> {
    if desktop.maintenance {
        return Err("恢复尚未完成，已停止写入".into());
    }
    if window.label() == "main" {
        return super::ensure(window, desktop, generation);
    }
    let hwnd = window.hwnd().map_err(|error| error.to_string())?.0 as isize;
    if window.label() != "companion"
        || state.hwnd != hwnd
        || hwnd == 0
        || state.generation != generation
    {
        return Err("浮窗已更新，请重新打开".into());
    }
    Ok(())
}
fn document(state: &Runtime) -> Result<Document, String> {
    state
        .store
        .as_ref()
        .map(|s| s.value.clone())
        .map_err(Clone::clone)
}
#[tauri::command]
pub fn companion_load(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
) -> Result<Document, String> {
    let desktop = app.state::<super::Runtime>();
    let desktop = desktop.lock().map_err(|_| "状态锁失败")?;
    let state = app.state::<Companion>();
    let state = state.0.lock().map_err(|_| "浮窗状态锁失败")?;
    authorize(&window, &desktop, &state, generation)?;
    document(&state)
}
#[tauri::command]
pub fn companion_save(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
    expected_revision: u64,
    command: Edit,
) -> Result<Document, String> {
    let result = {
        let desktop = app.state::<super::Runtime>();
        let desktop = desktop.lock().map_err(|_| "状态锁失败")?;
        let state = app.state::<Companion>();
        let mut state = state.0.lock().map_err(|_| "浮窗状态锁失败")?;
        authorize(&window, &desktop, &state, generation)?;
        if desktop.service.snapshot().tracking.version < 3 {
            return Err("请先完成数据升级".into());
        }
        let store = state.store.as_mut().map_err(|e| e.clone())?;
        if store.value.revision != expected_revision {
            return Err("收集内容已更新，请重新载入后再保存；当前输入已保留".into());
        }
        let mut next = store.value.clone();
        next.edit(command, super::clock::now())?;
        store.save(desktop.disk.as_ref(), next)?;
        store.value.clone()
    };
    emit_data(&app, &result);
    publish(&app);
    Ok(result)
}
#[tauri::command]
pub fn companion_convert(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
    expected_revision: u64,
    record_id: String,
) -> Result<Document, String> {
    let value = {
        let desktop = app.state::<super::Runtime>();
        let mut desktop = desktop.lock().map_err(|_| "状态锁失败")?;
        let state = app.state::<Companion>();
        let mut state = state.0.lock().map_err(|_| "浮窗状态锁失败")?;
        authorize(&window, &desktop, &state, generation)?;
        let now = super::clock::now();
        let day = super::clock::day(now);
        let id = uuid::Uuid::new_v4().to_string();
        desktop
            .service
            .convert_note(
                &record_id,
                expected_revision,
                Context {
                    now,
                    local_day: &day,
                    new_id: &id,
                },
            )
            .map_err(|e| e.message)?;
        state.store = Store::open(desktop.disk.as_ref());
        document(&state)?
    };
    emit_data(&app, &value);
    super::emit_state(&app);
    publish(&app);
    Ok(value)
}
fn emit_data(app: &AppHandle, document: &Document) {
    let _ = app.emit_to("main", "catch:companion-data", document);
    let _ = app.emit_to("companion", "catch:companion-data", document);
}
fn payload(app: &AppHandle) -> Result<Value, String> {
    let desktop = app.state::<super::Runtime>();
    let desktop = desktop.lock().map_err(|_| "状态锁失败")?;
    let state = app.state::<Companion>();
    let state = state.0.lock().map_err(|_| "浮窗状态锁失败")?;
    Ok(
        json!({"generation":state.generation,"state":desktop.service.snapshot(),"document":document(&state)?,"now":super::clock::now(),"growth":super::growth_view(&desktop,super::clock::now())?,"uiScale":desktop.preferences.ui_scale,"edge":state.edge,"mode":state.mode,"breakDue":state.break_due.as_ref().map(|due| &due.id),"foregroundId":desktop.view.saved().body.get("foregroundId")}),
    )
}
pub fn publish(app: &AppHandle) {
    super::tray::refresh(app);
    if app.get_webview_window("companion").is_some() {
        if let Ok(payload) = payload(app) {
            let _ = app.emit_to("companion", "catch:companion-state", payload);
        }
    }
}
pub fn available(app: &AppHandle) -> bool {
    let d = app.state::<super::Runtime>();
    let Ok(d) = d.lock() else {
        return false;
    };
    d.service.snapshot().tracking.version >= 3
}
// Does not acquire Desktop: callers may already hold the application mutex.
pub fn growth_enabled(app: &AppHandle) -> bool {
    let Some(state) = app.try_state::<Companion>() else {
        return true;
    };
    let Ok(state) = state.0.lock() else {
        return false;
    };
    state
        .store
        .as_ref()
        .is_ok_and(|s| s.value.variant == catch_app::companion_data::Variant::Plant)
}
pub fn set_variant(
    app: &AppHandle,
    variant: catch_app::companion_data::Variant,
) -> Result<(), String> {
    let value = {
        let desktop = app.state::<super::Runtime>();
        let desktop = desktop.lock().map_err(|_| "状态锁失败")?;
        if desktop.maintenance || desktop.service.snapshot().tracking.version < 3 {
            return Err("请先完成数据升级与恢复".into());
        }
        let state = app.state::<Companion>();
        let mut state = state.0.lock().map_err(|_| "浮窗状态锁失败")?;
        let store = state.store.as_mut().map_err(|e| e.clone())?;
        let mut next = store.value.clone();
        next.variant = variant;
        store.save(desktop.disk.as_ref(), next)?;
        store.value.clone()
    };
    emit_data(app, &value);
    publish(app);
    super::native::redraw(app);
    Ok(())
}
pub fn timer_text(app: &AppHandle) -> Option<String> {
    let desktop = app.state::<super::Runtime>();
    let desktop = desktop.lock().ok()?;
    let state = app.try_state::<Companion>()?;
    let state = state.0.lock().ok()?;
    if state.store.as_ref().ok()?.value.variant != catch_app::companion_data::Variant::Timer {
        return None;
    }
    let now = super::clock::now();
    let snapshot = desktop.service.snapshot();
    let selected = state
        .store
        .as_ref()
        .ok()?
        .value
        .break_state
        .as_ref()
        .map(|rest| rest.target_id.as_str())
        .or_else(|| {
            desktop
                .view
                .saved()
                .body
                .get("foregroundId")
                .and_then(Value::as_str)
        });
    let target = snapshot.tracking.current().or_else(|| {
        snapshot
            .tracking
            .activities
            .iter()
            .find(|m| m.status == Status::Paused && Some(m.id.as_str()) == selected)
            .or_else(|| {
                snapshot
                    .tracking
                    .activities
                    .iter()
                    .filter(|m| m.status == Status::Paused)
                    .max_by_key(|m| {
                        catch_core::tracking::timestamp(&m.updated_at).unwrap_or(i64::MIN)
                    })
            })
    });
    let elapsed = target
        .and_then(|m| m.sessions.as_ref())
        .and_then(|s| s.last())
        .map(|s| {
            s.segments
                .iter()
                .map(|s| {
                    let start = chrono::DateTime::parse_from_rfc3339(&s.start)
                        .map(|d| d.timestamp_millis())
                        .unwrap_or(now);
                    let end = s
                        .end
                        .as_ref()
                        .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
                        .map(|d| d.timestamp_millis())
                        .unwrap_or(now);
                    (end - start).max(0)
                })
                .sum::<i64>()
        })
        .unwrap_or(0)
        / 1000;
    Some(format!(
        "{:02}:{:02}:{:02}",
        elapsed / 3600,
        elapsed / 60 % 60,
        elapsed % 60
    ))
}
#[tauri::command]
pub fn companion_boot(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
) -> Result<Value, String> {
    companion_load(window, app.clone(), generation)?;
    payload(&app)
}
fn execute(desktop: &mut super::Desktop, command: Command) -> Result<(), String> {
    let now = super::clock::now();
    let day = super::clock::day(now);
    let id = uuid::Uuid::new_v4().to_string();
    desktop
        .service
        .execute(
            Request {
                request_id: uuid::Uuid::new_v4().to_string(),
                expected_revision: desktop.service.snapshot().tracking.revision,
                operation: UserCommand::Tracking(command),
            },
            Context {
                now,
                local_day: &day,
                new_id: &id,
            },
        )
        .map_err(|error| error.message)?;
    Ok(())
}
fn start_break(service: &mut catch_app::Service, now: i64) -> Result<(), String> {
    service
        .interrupt(now, "break")
        .map_err(|error| error.message)?;
    Ok(())
}
fn save_context(desktop: &mut super::Desktop) -> Result<(), String> {
    let Some(id) = desktop
        .service
        .snapshot()
        .tracking
        .current()
        .map(|m| m.id.clone())
    else {
        return Ok(());
    };
    let draft = desktop
        .view
        .saved()
        .body
        .get("currentWorkDrafts")
        .and_then(|d| d.get(&id))
        .and_then(Value::as_str)
        .map(String::from);
    if let Some(content) = draft {
        execute(
            desktop,
            Command::SetCurrentWork {
                activity_id: id,
                content,
            },
        )?;
    }
    Ok(())
}
fn matches_break_event(
    rest: Option<&catch_app::companion_data::BreakState>,
    id: &str,
    started_at: Option<i64>,
) -> bool {
    rest.is_some_and(|rest| rest.target_id == id && Some(rest.started_at) == started_at)
}

#[derive(Debug, PartialEq, Eq)]
struct BreakDue {
    id: String,
    segment_start: String,
}

#[derive(Debug, PartialEq, Eq)]
enum DueNotice {
    None,
    First,
    Repeat,
}

fn continuous_break_due(
    due: &mut Option<BreakDue>,
    current: Option<&catch_core::tracking::Matter>,
    settings: &catch_app::companion_data::BreakSettings,
    now: i64,
) -> DueNotice {
    let active = current.and_then(|matter| {
        matter.segments.last().map(|segment| BreakDue {
            id: matter.id.clone(),
            segment_start: segment.start.clone(),
        })
    });
    if !settings.enabled || active.is_none() {
        *due = None;
        return DueNotice::None;
    }
    if *due == active {
        return DueNotice::Repeat;
    }
    *due = None;
    let since = active
        .as_ref()
        .and_then(|active| catch_core::tracking::timestamp(&active.segment_start).ok())
        .unwrap_or(now);
    if now - since >= i64::from(settings.after_minutes) * 60_000 {
        *due = active;
        DueNotice::First
    } else {
        DueNotice::None
    }
}

#[derive(Debug, PartialEq, Eq)]
enum BreakTick {
    Waiting,
    Cancel,
    Notify(String),
}

fn break_tick(
    rest: &catch_app::companion_data::BreakState,
    tracking: &catch_core::tracking::Document,
    last_event: Option<&str>,
    now: i64,
) -> BreakTick {
    if !tracking.activities.iter().any(|matter| {
        matter.id == rest.target_id
            && matter.status == Status::Paused
            && matter.pause_reason.as_deref() == Some("break")
    }) || tracking.current().is_some()
    {
        return BreakTick::Cancel;
    }
    let key = format!("{}:{}", rest.target_id, rest.ends_at);
    if now >= rest.ends_at && last_event != Some(key.as_str()) {
        BreakTick::Notify(key)
    } else {
        BreakTick::Waiting
    }
}

pub fn action(
    app: &AppHandle,
    kind: &str,
    id: &str,
    started_at: Option<i64>,
) -> Result<(), String> {
    let result = action_inner(app, kind, id, started_at);
    // Tracking can be durable even when the following rest-sidecar write fails.
    super::emit_state(app);
    super::native::redraw(app);
    publish(app);
    result
}
fn action_inner(
    app: &AppHandle,
    kind: &str,
    id: &str,
    started_at: Option<i64>,
) -> Result<(), String> {
    {
        let desktop = app.state::<super::Runtime>();
        let mut desktop = desktop.lock().map_err(|_| "状态锁失败")?;
        if desktop.maintenance {
            return Err("恢复尚未完成，已停止写入".into());
        }
        let snapshot = desktop.service.snapshot();
        if snapshot.tracking.version < 3 {
            return Err("请先完成数据升级".into());
        }
        if kind == "end-break" {
            let state = app.state::<Companion>();
            let state = state.0.lock().map_err(|_| "浮窗状态锁失败")?;
            let doc = document(&state)?;
            if !matches_break_event(doc.break_state.as_ref(), id, started_at) {
                return Err("休息安排已变化，请按当前休息状态继续".into());
            }
        }
        match kind {
            "pause" | "break" => {
                if !snapshot.tracking.current().is_some_and(|m| m.id == id) {
                    return Err("当前事项已变化，请重新选择".into());
                }
                save_context(&mut desktop)?;
                if kind == "break" {
                    start_break(&mut desktop.service, super::clock::now())?;
                } else {
                    execute(
                        &mut desktop,
                        Command::Pause {
                            reason: "manual".into(),
                            cutoff: None,
                        },
                    )?;
                }
                if kind == "break" {
                    let state = app.state::<Companion>();
                    let mut state = state.0.lock().map_err(|_| "浮窗状态锁失败")?;
                    let store = state.store.as_mut().map_err(|e| e.clone())?;
                    let mut next = store.value.clone();
                    let now = super::clock::now();
                    next.break_state = Some(catch_app::companion_data::BreakState {
                        target_id: id.into(),
                        started_at: now,
                        ends_at: now + i64::from(next.break_settings.duration_minutes) * 60_000,
                    });
                    store.save(desktop.disk.as_ref(), next).map_err(|e| {
                        format!("计时已暂停，但休息安排保存未完成；请核对当前状态后重试：{e}")
                    })?;
                    emit_data(app, &store.value);
                    state.break_due = None;
                }
            }
            "resume" | "switch" | "end-break" => {
                if !snapshot
                    .tracking
                    .activities
                    .iter()
                    .any(|m| m.id == id && m.status == Status::Paused)
                {
                    return Err("该事项已变化，请重新选择暂停事项".into());
                }
                save_context(&mut desktop)?;
                execute(
                    &mut desktop,
                    Command::Resume {
                        id: Some(id.into()),
                    },
                )?;
            }
            _ => return Err("未知浮窗操作".into()),
        }
        if kind != "break" {
            let state = app.state::<Companion>();
            let mut state = state.0.lock().map_err(|_| "浮窗状态锁失败")?;
            let store = state.store.as_mut().map_err(|e| e.clone())?;
            if store.value.break_state.is_some() {
                let mut next = store.value.clone();
                next.break_state = None;
                store.save(desktop.disk.as_ref(), next).map_err(|e| {
                    format!("计时状态已更新，但旧休息安排清理未完成；请核对当前状态后重试：{e}")
                })?;
                emit_data(app, &store.value);
            }
            state.break_due = None;
        }
    }
    Ok(())
}
#[tauri::command]
pub fn companion_action(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
    kind: String,
    id: String,
    started_at: Option<i64>,
) -> Result<(), String> {
    companion_load(window, app.clone(), generation)?;
    action(&app, &kind, &id, started_at)
}
pub fn routed_action(app: &AppHandle, kind: &str, id: &str) {
    if app.get_webview_window("main").is_some() {
        let _ = app.emit_to(
            "main",
            "catch:companion-action",
            json!({"kind":kind,"id":id}),
        );
    } else if let Err(error) = action(app, kind, id, None) {
        super::report(app, error);
    }
}
pub fn is_open(app: &AppHandle) -> bool {
    app.get_webview_window("companion").is_some()
        && app
            .try_state::<Companion>()
            .and_then(|state| state.0.lock().ok().map(|state| state.hwnd != 0))
            .unwrap_or(false)
}
pub fn close(app: &AppHandle) {
    let window = app.get_webview_window("companion");
    let had_window = window.is_some();
    if let Some(window) = window {
        let _ = window.destroy();
    }
    let mut anchor = None;
    if let Some(state) = app.try_state::<Companion>() {
        if let Ok(mut state) = state.0.lock() {
            state.hwnd = 0;
            if had_window {
                anchor = Some(state.anchor);
            }
        }
    }
    if app.get_webview_window("main").is_none() {
        let _ = super::native::show(app, anchor);
    }
}
pub fn open(app: &AppHandle, mode: &str) {
    if OPENING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    let mode = mode.to_string();
    std::thread::spawn(move || {
        open_inner(&app, &mode);
        OPENING.store(false, Ordering::SeqCst);
    });
}
fn open_inner(app: &AppHandle, mode: &str) {
    if app.get_webview_window("main").is_some() {
        let _ = app.emit_to("main", "catch:companion-open", mode);
        super::expand(app);
        return;
    }
    if let Some(window) = app.get_webview_window("companion") {
        if let Some(state) = app.try_state::<Companion>() {
            if let Ok(mut state) = state.0.lock() {
                state.mode = mode.into();
            }
        }
        publish(app);
        if mode == "note" {
            let _ = window.set_focus();
        }
        return;
    }
    let result = (|| -> Result<(), String> {
        let anchor = super::native::position(app).unwrap_or(tauri::PhysicalPosition::new(80, 80));
        let monitor = app
            .available_monitors()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|m| {
                let p = m.position();
                let s = m.size();
                anchor.x >= p.x
                    && anchor.y >= p.y
                    && anchor.x < p.x + s.width as i32
                    && anchor.y < p.y + s.height as i32
            })
            .or(app.primary_monitor().map_err(|e| e.to_string())?)
            .ok_or("无法取得屏幕工作区")?;
        let work = monitor.work_area();
        let dpi = monitor.scale_factor();
        let scale = {
            let d = app.state::<super::Runtime>();
            let d = d.lock().map_err(|_| "状态锁失败")?;
            f64::from(d.preferences.ui_scale) / 100.
        };
        let width = (320. * dpi * scale).ceil().min(f64::from(work.size.width)) as u32;
        let height = (430. * dpi * scale).ceil().min(f64::from(work.size.height)) as u32;
        let right = anchor.x + width as i32 > work.position.x + work.size.width as i32;
        let bottom = anchor.y + height as i32 > work.position.y + work.size.height as i32;
        let edge = format!(
            "{}{}",
            if bottom { "b" } else { "t" },
            if right { "r" } else { "l" }
        );
        let x = (if right {
            anchor.x + (64. * dpi) as i32 - width as i32
        } else {
            anchor.x
        })
        .clamp(
            work.position.x,
            work.position.x + (work.size.width - width) as i32,
        );
        let y = (if bottom {
            anchor.y + (64. * dpi) as i32 - height as i32
        } else {
            anchor.y
        })
        .clamp(
            work.position.y,
            work.position.y + (work.size.height - height) as i32,
        );
        let generation = {
            let s = app.state::<Companion>();
            let mut s = s.0.lock().map_err(|_| "浮窗状态锁失败")?;
            document(&s)?;
            s.generation = s.generation.checked_add(1).ok_or("窗口版本超出范围")?;
            s.anchor = anchor;
            s.edge = edge;
            s.mode = mode.into();
            s.generation
        };
        let window = WebviewWindowBuilder::new(
            app,
            "companion",
            tauri::WebviewUrl::App(format!("companion.html?generation={generation}").into()),
        )
        .title("Catch 浮窗")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(acceptance_mode().is_none())
        .resizable(false)
        .focused(false)
        .visible(false)
        .build()
        .map_err(|e| e.to_string())?;
        window
            .set_size(tauri::PhysicalSize::new(width, height))
            .map_err(|e| e.to_string())?;
        window
            .set_position(tauri::PhysicalPosition::new(x, y))
            .map_err(|e| e.to_string())?;
        {
            let s = app.state::<Companion>();
            let mut s = s.0.lock().map_err(|_| "浮窗状态锁失败")?;
            s.hwnd = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
        }
        window.on_window_event({
            let app = app.clone();
            move |event| match event {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = app.emit_to("companion", "catch:companion-blur", ());
                }
                tauri::WindowEvent::Focused(false) => {
                    let _ = app.emit_to("companion", "catch:companion-blur", ());
                }
                _ => {}
            }
        });
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(5));
            if let Some(w) = app.get_webview_window("companion") {
                if !w.is_visible().unwrap_or(false) {
                    close(&app);
                    super::report(&app, "浮窗载入超时，已保留原入口".into());
                }
            }
        });
        Ok(())
    })();
    if let Err(error) = result {
        close(app);
        super::report(app, error);
    }
}
#[tauri::command]
pub fn companion_ready(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
) -> Result<(), String> {
    companion_load(window.clone(), app.clone(), generation)?;
    window.show().map_err(|e| e.to_string())?;
    super::native::hide(&app);
    let focus = {
        let s = app.state::<Companion>();
        let s = s.0.lock().map_err(|_| "浮窗状态锁失败")?;
        s.mode == "note"
    };
    if focus {
        window.set_focus().map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[tauri::command]
pub fn companion_close(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
) -> Result<(), String> {
    companion_load(window, app.clone(), generation)?;
    close(&app);
    Ok(())
}
#[tauri::command]
pub fn companion_open_main(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
) -> Result<(), String> {
    companion_load(window, app.clone(), generation)?;
    close(&app);
    super::expand(&app);
    Ok(())
}
#[tauri::command]
pub fn companion_quit(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
) -> Result<(), String> {
    companion_load(window, app.clone(), generation)?;
    super::request_exit(&app, true)
}
#[tauri::command]
pub fn companion_move(
    window: WebviewWindow,
    app: AppHandle,
    generation: u64,
    dx: f64,
    dy: f64,
) -> Result<(), String> {
    companion_load(window.clone(), app.clone(), generation)?;
    if !dx.is_finite() || !dy.is_finite() || dx.abs() > 2000. || dy.abs() > 2000. {
        return Err("移动距离无效".into());
    }
    let factor = window.scale_factor().map_err(|e| e.to_string())?;
    let position = window.outer_position().map_err(|e| e.to_string())?;
    window
        .set_position(tauri::PhysicalPosition::new(
            position.x + (dx * factor) as i32,
            position.y + (dy * factor) as i32,
        ))
        .map_err(|e| e.to_string())?;
    let state = app.state::<Companion>();
    let mut state = state.0.lock().map_err(|_| "浮窗状态锁失败")?;
    state.anchor.x += (dx * factor) as i32;
    state.anchor.y += (dy * factor) as i32;
    let anchor = state.anchor;
    drop(state);
    super::remember_native_position(&app, anchor);
    Ok(())
}
pub fn tick(app: &AppHandle) {
    let now = super::clock::now();
    let _ = app.emit_to("companion", "catch:companion-tick", now);
    let result = (|| -> Result<Option<Value>, String> {
        let desktop = app.state::<super::Runtime>();
        let desktop = desktop.lock().map_err(|_| "状态锁失败")?;
        if desktop.maintenance {
            return Ok(None);
        }
        let state = app.state::<Companion>();
        let mut state = state.0.lock().map_err(|_| "浮窗状态锁失败")?;
        let doc = document(&state)?;
        let snapshot = desktop.service.snapshot();
        if let Some(rest) = doc.break_state {
            match break_tick(
                &rest,
                &snapshot.tracking,
                state.last_break_event.as_deref(),
                now,
            ) {
                BreakTick::Cancel => {
                    let store = state.store.as_mut().map_err(|e| e.clone())?;
                    let mut next = store.value.clone();
                    next.break_state = None;
                    store.save(desktop.disk.as_ref(), next)?;
                    emit_data(app, &store.value);
                    state.break_due = None;
                    state.last_break_event = None;
                    return Ok(Some(json!({"kind":"cancelled","id":rest.target_id})));
                }
                BreakTick::Notify(key) => {
                    state.last_break_event = Some(key);
                    return Ok(Some(json!({"kind":"ended","id":rest.target_id})));
                }
                BreakTick::Waiting => {}
            }
            return Ok(None);
        }
        let current = snapshot.tracking.current();
        match (
            current,
            continuous_break_due(&mut state.break_due, current, &doc.break_settings, now),
        ) {
            (Some(current), DueNotice::Repeat) => {
                let _ = app.emit_to("main", "catch:break", json!({"kind":"due","id":current.id}));
            }
            (Some(current), DueNotice::First) => {
                return Ok(Some(json!({"kind":"due","id":current.id})));
            }
            _ => {}
        }
        Ok(None)
    })();
    match result {
        Ok(Some(event)) => {
            let _ = app.emit("catch:break", event);
            publish(app);
        }
        Ok(None) => {}
        Err(error) => super::report(app, error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use catch_app::companion_data::BreakState;
    use catch_core::tracking;

    fn resting() -> (tracking::Document, BreakState) {
        let tracking = tracking::Document::default()
            .apply(
                &Command::Start {
                    name: "Synthetic rest target".into(),
                    todo_id: None,
                    resources: vec![],
                },
                0,
                tracking::Context {
                    now: 0,
                    new_id: "target",
                },
            )
            .unwrap()
            .apply(
                &Command::Pause {
                    reason: "break".into(),
                    cutoff: None,
                },
                1,
                tracking::Context {
                    now: 1_000,
                    new_id: "unused",
                },
            )
            .unwrap();
        let rest = BreakState {
            target_id: "target".into(),
            started_at: 1_000,
            ends_at: 61_000,
        };
        (tracking, rest)
    }

    #[test]
    fn rest_deadline_only_notifies_once_and_never_resumes_tracking() {
        let (tracking, rest) = resting();
        let before = tracking.clone();
        assert_eq!(
            break_tick(&rest, &tracking, None, 60_999),
            BreakTick::Waiting
        );
        let BreakTick::Notify(key) = break_tick(&rest, &tracking, None, 61_000) else {
            panic!("deadline must produce a notification");
        };
        assert_eq!(
            break_tick(&rest, &tracking, Some(&key), 120_000),
            BreakTick::Waiting
        );
        assert_eq!(tracking, before);
        assert!(tracking.current().is_none());
        assert_eq!(tracking.activities[0].status, Status::Paused);
    }

    #[test]
    fn rest_cancels_when_target_disappears_finishes_or_changes_pause_reason() {
        let (tracking, rest) = resting();
        let mut missing = tracking.clone();
        missing.activities[0].id = "replacement".into();
        let mut completed = tracking.clone();
        completed.activities[0].status = Status::Completed;
        let mut changed = tracking;
        changed.activities[0].pause_reason = Some("manual".into());
        for invalid in [missing, completed, changed] {
            // Invalid rest state cancels even after its notification deadline.
            assert_eq!(
                break_tick(&rest, &invalid, None, 120_000),
                BreakTick::Cancel
            );
        }
    }

    #[test]
    fn another_running_matter_cancels_rest_without_resuming_target() {
        let (mut tracking, rest) = resting();
        let mut other = tracking.activities[0].clone();
        other.id = "other".into();
        other.status = Status::Running;
        other.pause_reason = None;
        tracking.activities.push(other);
        let before = tracking.clone();
        assert_eq!(
            break_tick(&rest, &tracking, None, 120_000),
            BreakTick::Cancel
        );
        assert_eq!(tracking, before);
        assert_eq!(tracking.activities[0].status, Status::Paused);
    }

    #[test]
    fn end_break_rejects_stale_start_tokens_and_changed_targets() {
        let (_, rest) = resting();
        assert!(matches_break_event(Some(&rest), "target", Some(1_000)));
        assert!(!matches_break_event(Some(&rest), "target", Some(999)));
        assert!(!matches_break_event(Some(&rest), "target", None));
        assert!(!matches_break_event(Some(&rest), "old-target", Some(1_000)));
        assert!(!matches_break_event(None, "target", Some(1_000)));
        let later = BreakState {
            started_at: 2_000,
            ..rest
        };
        assert!(!matches_break_event(Some(&later), "target", Some(1_000)));
        assert!(matches_break_event(Some(&later), "target", Some(2_000)));
    }

    fn apply(tracking: tracking::Document, command: Command, now: i64) -> tracking::Document {
        tracking
            .apply(
                &command,
                tracking.revision,
                tracking::Context {
                    now,
                    new_id: "unused",
                },
            )
            .unwrap()
    }

    #[test]
    fn same_matter_resume_starts_a_fresh_continuous_reminder_interval() {
        let (tracking, _) = resting();
        let tracking = apply(tracking, Command::Resume { id: None }, 2_000);
        let settings = catch_app::companion_data::BreakSettings {
            enabled: true,
            after_minutes: 1,
            duration_minutes: 1,
        };
        let mut due = None;
        assert_eq!(
            continuous_break_due(&mut due, tracking.current(), &settings, 62_000),
            DueNotice::First
        );
        assert_eq!(
            continuous_break_due(&mut due, tracking.current(), &settings, 62_001),
            DueNotice::Repeat
        );
        let tracking = apply(
            tracking,
            Command::Pause {
                reason: "manual".into(),
                cutoff: None,
            },
            63_000,
        );
        let tracking = apply(tracking, Command::Resume { id: None }, 64_000);
        // Pause and resume may both occur between native ticks.
        assert_eq!(
            continuous_break_due(&mut due, tracking.current(), &settings, 64_000),
            DueNotice::None
        );
        assert!(due.is_none());
        assert_eq!(
            continuous_break_due(&mut due, tracking.current(), &settings, 123_999),
            DueNotice::None
        );
        assert_eq!(
            continuous_break_due(&mut due, tracking.current(), &settings, 124_000),
            DueNotice::First
        );
    }

    #[test]
    fn continuous_reminder_clears_for_no_current_other_matter_or_disabled_settings() {
        let (tracking, _) = resting();
        let tracking = apply(tracking, Command::Resume { id: None }, 2_000);
        let settings = catch_app::companion_data::BreakSettings {
            enabled: true,
            after_minutes: 1,
            duration_minutes: 1,
        };
        let mut due = None;
        continuous_break_due(&mut due, tracking.current(), &settings, 62_000);
        assert_eq!(
            continuous_break_due(&mut due, None, &settings, 62_001),
            DueNotice::None
        );
        assert!(due.is_none());
        continuous_break_due(&mut due, tracking.current(), &settings, 62_002);
        let mut other = tracking.current().unwrap().clone();
        other.id = "other".into();
        other.segments.last_mut().unwrap().start = tracking::iso(62_003).unwrap();
        assert_eq!(
            continuous_break_due(&mut due, Some(&other), &settings, 62_003),
            DueNotice::None
        );
        assert!(due.is_none());
        continuous_break_due(&mut due, tracking.current(), &settings, 62_004);
        let disabled = catch_app::companion_data::BreakSettings {
            enabled: false,
            ..settings
        };
        assert_eq!(
            continuous_break_due(&mut due, tracking.current(), &disabled, 62_005),
            DueNotice::None
        );
        assert!(due.is_none());
    }

    #[test]
    fn trusted_break_persists_without_counting_rest_but_renderer_break_is_rejected() {
        use catch_app::{profile, Service};
        use catch_storage::{Disk, FileDisk};
        use std::sync::Arc;

        fn context(now: i64) -> Context<'static> {
            Context {
                now,
                local_day: "1970-01-01",
                new_id: "target",
            }
        }
        fn command(
            service: &mut Service,
            command: Command,
            now: i64,
        ) -> catch_app::Result<catch_app::Snapshot> {
            service.execute(
                Request {
                    request_id: uuid::Uuid::new_v4().to_string(),
                    expected_revision: service.snapshot().tracking.revision,
                    operation: UserCommand::Tracking(command),
                },
                context(now),
            )
        }

        let directory = tempfile::tempdir().unwrap();
        let disk = Arc::new(FileDisk::new(directory.path()).unwrap());
        let candidate = profile::prepare_generation2(Default::default(), context(0)).unwrap();
        for (name, bytes) in candidate {
            disk.write_atomic(&name, &bytes).unwrap();
        }
        let mut service = Service::open(disk.clone(), context(0)).unwrap();
        command(
            &mut service,
            Command::Start {
                name: "Synthetic native rest".into(),
                todo_id: None,
                resources: vec![],
            },
            0,
        )
        .unwrap();
        command(
            &mut service,
            Command::SetCurrentWork {
                activity_id: "target".into(),
                content: "Continue this context".into(),
            },
            1_000,
        )
        .unwrap();
        let before = service.snapshot().tracking;
        let bytes_before = disk.read("activity-log.json").unwrap();
        assert!(command(
            &mut service,
            Command::Pause {
                reason: "break".into(),
                cutoff: None,
            },
            60_000,
        )
        .is_err());
        assert_eq!(service.snapshot().tracking, before);
        assert_eq!(disk.read("activity-log.json").unwrap(), bytes_before);

        start_break(&mut service, 60_000).unwrap();
        let paused = service.snapshot().tracking;
        assert!(paused.current().is_none());
        assert_eq!(paused.activities[0].status, Status::Paused);
        assert_eq!(paused.activities[0].pause_reason.as_deref(), Some("break"));
        drop(service);
        let mut service = Service::open(disk.clone(), context(360_000)).unwrap();
        assert_eq!(service.snapshot().tracking, paused);
        command(&mut service, Command::Resume { id: None }, 360_000).unwrap();
        start_break(&mut service, 420_000).unwrap();

        let persisted: tracking::Document =
            serde_json::from_slice(&disk.read("activity-log.json").unwrap().unwrap()).unwrap();
        assert_eq!(persisted, service.snapshot().tracking);
        let matter = &persisted.activities[0];
        assert_eq!(
            matter.current_work.as_deref(),
            Some("Continue this context")
        );
        let elapsed: i64 = matter
            .segments
            .iter()
            .map(|segment| {
                tracking::timestamp(segment.end.as_deref().unwrap()).unwrap()
                    - tracking::timestamp(&segment.start).unwrap()
            })
            .sum();
        assert_eq!(elapsed, 120_000);
        let session_elapsed: i64 = matter
            .sessions
            .as_ref()
            .unwrap()
            .iter()
            .flat_map(|session| &session.segments)
            .map(|segment| {
                tracking::timestamp(segment.end.as_deref().unwrap()).unwrap()
                    - tracking::timestamp(&segment.start).unwrap()
            })
            .sum();
        assert_eq!(session_elapsed, elapsed);
    }
}
