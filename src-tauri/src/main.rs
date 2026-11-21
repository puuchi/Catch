#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod accessibility;
mod clock;
mod companion;
mod data_safety;
mod native;
mod preferences;
mod reminders;
mod tray;
use catch_app::{
    view_session::{Phase, Session, UiState},
    Context, Request, Service,
};
use catch_core::{
    growth::DayBounds,
    resources::{Kind, Owner},
};
use catch_storage::{Disk, FileDisk, ProfileLock};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
static EXITING: AtomicBool = AtomicBool::new(false);
const MIN_CONTENT_WIDTH: f64 = 260.;
const DEFAULT_UI_SCALE: u16 = 115;
fn valid_ui_scale(scale: u16) -> bool {
    [100, 115, 130, 150].contains(&scale)
}
fn minimum_main_size(dpr: f64, scale: f64) -> Option<tauri::PhysicalSize<u32>> {
    if !dpr.is_finite()
        || !scale.is_finite()
        || !(0.5..=16.).contains(&dpr)
        || !(0.5..=8.).contains(&scale)
    {
        return None;
    }
    Some(tauri::PhysicalSize::new(
        (MIN_CONTENT_WIDTH * dpr).ceil() as u32,
        (300. * scale).ceil() as u32,
    ))
}
fn framed_minimum(
    content: tauri::PhysicalSize<u32>,
    inner: tauri::PhysicalSize<u32>,
    outer: tauri::PhysicalSize<u32>,
) -> tauri::PhysicalSize<u32> {
    tauri::PhysicalSize::new(
        content
            .width
            .saturating_add(outer.width.saturating_sub(inner.width)),
        content
            .height
            .saturating_add(outer.height.saturating_sub(inner.height)),
    )
}
fn scaled_minimum(dpr: f64, scale: f64, ui_scale: u16) -> Option<tauri::PhysicalSize<u32>> {
    minimum_main_size(dpr, scale)?;
    if !valid_ui_scale(ui_scale) {
        return None;
    }
    let zoom = f64::from(ui_scale) / 100.;
    Some(tauri::PhysicalSize::new(
        (MIN_CONTENT_WIDTH * dpr * zoom).ceil() as u32,
        (300. * scale * zoom).ceil() as u32,
    ))
}
fn fit_minimum_to_work_area(
    minimum: tauri::PhysicalSize<u32>,
    inner: tauri::PhysicalSize<u32>,
    outer: tauri::PhysicalSize<u32>,
    work: tauri::PhysicalSize<u32>,
) -> tauri::PhysicalSize<u32> {
    tauri::PhysicalSize::new(
        minimum.width.min(
            work.width
                .saturating_sub(outer.width.saturating_sub(inner.width))
                .max(1),
        ),
        minimum.height.min(
            work.height
                .saturating_sub(outer.height.saturating_sub(inner.height))
                .max(1),
        ),
    )
}
// Constraints belong to an HWND, not the process: collapse destroys the WebView.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MainMinimum {
    hwnd: isize,
    generation: u64,
    size: tauri::PhysicalSize<u32>,
}
impl MainMinimum {
    fn correction(self, current: tauri::PhysicalSize<u32>) -> Option<tauri::PhysicalSize<u32>> {
        let corrected = tauri::PhysicalSize::new(
            current.width.max(self.size.width),
            current.height.max(self.size.height),
        );
        (corrected != current).then_some(corrected)
    }
}
type Runtime = Mutex<Desktop>;
struct Desktop {
    directory: PathBuf,
    maintenance: bool,
    service: Service,
    view: Session,
    disk: Arc<dyn Disk>,
    preferences: Preferences,
    hwnd: isize,
    day: String,
    _lock: ProfileLock,
    isolated: bool,
    layout: Value,
    minimum_size: Option<MainMinimum>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    transparency: u8,
    pinned: bool,
    #[serde(
        rename = "uiScale",
        deserialize_with = "preferences::deserialize_ui_scale"
    )]
    ui_scale: u16,
    width: f64,
    height: f64,
    main_position: Option<tauri::PhysicalPosition<i32>>,
    bubble_position: Option<tauri::PhysicalPosition<i32>>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            transparency: 0,
            pinned: true,
            ui_scale: DEFAULT_UI_SCALE,
            width: 320.,
            height: 510.,
            main_position: None,
            bubble_position: None,
        }
    }
}
impl Preferences {
    fn validated(mut self) -> Self {
        self.width = if self.width.is_finite() {
            self.width.clamp(MIN_CONTENT_WIDTH, 1200.)
        } else {
            320.
        };
        self.height = if self.height.is_finite() {
            self.height.clamp(300., 1600.)
        } else {
            510.
        };
        self.transparency = 0;
        if !valid_ui_scale(self.ui_scale) {
            self.ui_scale = DEFAULT_UI_SCALE;
        }
        // Positions are physical pixels. Invalid/offscreen monitor positions
        // are fitted to the current work area before showing either surface.
        self.main_position = self
            .main_position
            .filter(|p| p.x.abs_diff(0) < 100_000 && p.y.abs_diff(0) < 100_000);
        self.bubble_position = self
            .bubble_position
            .filter(|p| p.x.abs_diff(0) < 100_000 && p.y.abs_diff(0) < 100_000);
        self
    }
}
fn ensure(window: &WebviewWindow, desktop: &Desktop, generation: u64) -> Result<(), String> {
    if desktop.maintenance {
        return Err("数据恢复尚未完成，请退出后重启，原件及完整备份已保留".into());
    }
    if window.label() != "main"
        || window.hwnd().map_err(|error| error.to_string())?.0 as isize != desktop.hwnd
    {
        return Err("窗口无此权限".into());
    }
    desktop.view.ensure(generation)
}
fn growth_view(desktop: &Desktop, now: i64) -> Result<catch_core::growth::View, String> {
    let day = clock::day(now);
    let (start, end) = clock::bounds(&day)?;
    desktop
        .service
        .growth_view(
            DayBounds {
                day: &day,
                start,
                end,
            },
            now,
        )
        .map_err(|error| error.message)
}
#[tauri::command]
fn boot(window: WebviewWindow, state: State<Runtime>) -> Result<Value, String> {
    let mut desktop = state.lock().map_err(|_| "状态锁失败")?;
    let generation = desktop.view.generation();
    let registered = window
        .app_handle()
        .get_webview_window("main")
        .ok_or("窗口已更新")?;
    if desktop.view.phase() == Phase::Opening
        && registered.hwnd().map_err(|error| error.to_string())?
            == window.hwnd().map_err(|error| error.to_string())?
    {
        desktop.hwnd = window.hwnd().map_err(|error| error.to_string())?.0 as isize;
    }
    ensure(&window, &desktop, generation)?;
    let now = clock::now();
    Ok(
        json!({"generation":generation,"state":desktop.service.snapshot(),"ui":desktop.view.saved(),"now":now,"growth":growth_view(&desktop,now)?,"preferences":desktop.preferences,"isolated":desktop.isolated,"trayAvailable":window.app_handle().tray_by_id("catch").is_some()}),
    )
}
#[tauri::command]
fn execute(
    window: WebviewWindow,
    app: AppHandle,
    state: State<Runtime>,
    generation: u64,
    request: Request,
) -> Result<catch_app::Reply, String> {
    let mut desktop = state.lock().map_err(|_| "状态锁失败")?;
    ensure(&window, &desktop, generation)?;
    let now = clock::now();
    let day = clock::day(now);
    let id = uuid::Uuid::new_v4().to_string();
    let result = desktop.service.execute(
        request,
        Context {
            now,
            local_day: &day,
            new_id: &id,
        },
    );
    let mut reply = catch_app::Reply::from_result(result, desktop.service.snapshot());
    reply.growth = Some(growth_view(&desktop, now)?);
    reply.now = Some(now);
    // The caller receives this authoritative snapshot in the command reply.
    // Only independently initiated changes need a separate state event.
    drop(desktop);
    native::redraw(&app);
    companion::publish(&app);
    Ok(reply)
}
#[tauri::command]
fn stash_ui(
    window: WebviewWindow,
    state: State<Runtime>,
    generation: u64,
    ui: UiState,
) -> Result<(), String> {
    let mut desktop = state.lock().map_err(|_| "状态锁失败")?;
    ensure(&window, &desktop, generation)?;
    desktop.view.stash(generation, ui)
}
#[tauri::command]
fn view_painted(
    window: WebviewWindow,
    app: AppHandle,
    state: State<Runtime>,
    generation: u64,
) -> Result<(), String> {
    let mut desktop = state.lock().map_err(|_| "状态锁失败")?;
    ensure(&window, &desktop, generation)?;
    if !desktop.view.painted(generation) {
        return Err("窗口绘制回调已过期".into());
    }
    drop(desktop);
    window.show().map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())?;
    native::hide(&app);
    diagnostics(&app);
    Ok(())
}
#[tauri::command]
fn collapse(
    window: WebviewWindow,
    app: AppHandle,
    state: State<Runtime>,
    generation: u64,
    ui: UiState,
) -> Result<(), String> {
    let position = window.outer_position().map_err(|error| error.to_string())?;
    let size = window.inner_size().map_err(|error| error.to_string())?;
    let scale = window.scale_factor().map_err(|error| error.to_string())?;
    let bubble_position = tauri::PhysicalPosition::new(
        position.x + (size.width as i32 - native::surface_side(scale)) / 2,
        position.y,
    );
    let mut desktop = state.lock().map_err(|_| "状态锁失败")?;
    ensure(&window, &desktop, generation)?;
    desktop.preferences.width = f64::from(size.width) / scale;
    desktop.preferences.height = f64::from(size.height) / scale;
    desktop.preferences.main_position = Some(position);
    desktop.preferences.bubble_position = Some(bubble_position);
    desktop.disk.write_atomic(
        "catch-preferences.json",
        &serde_json::to_vec(&desktop.preferences).map_err(|error| error.to_string())?,
    )?;
    desktop.view.prepare_collapse(generation, ui)?;
    drop(desktop);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        if let Err(error) = native::show(&handle, Some(bubble_position)) {
            if let Ok(mut desktop) = handle.state::<Runtime>().lock() {
                desktop.view.abort_collapse(generation);
            }
            report(&handle, error);
            return;
        }
        if let Err(error) = window.destroy() {
            if let Ok(mut desktop) = handle.state::<Runtime>().lock() {
                desktop.view.abort_collapse(generation);
            }
            native::hide(&handle);
            report(&handle, error.to_string());
        } else if let Ok(mut desktop) = handle.state::<Runtime>().lock() {
            desktop.view.finish_collapse(generation);
            desktop.hwnd = 0;
        }
        diagnostics(&handle);
        let settled = handle.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(800));
            diagnostics(&settled);
        });
    })
    .map_err(|error| error.to_string())
}
#[tauri::command]
fn report_layout(
    window: WebviewWindow,
    app: AppHandle,
    state: State<Runtime>,
    generation: u64,
    layout: Value,
) -> Result<(), String> {
    let inner = window.inner_size().map_err(|error| error.to_string())?;
    let outer = window.outer_size().map_err(|error| error.to_string())?;
    let work = window
        .current_monitor()
        .map_err(|error| error.to_string())?
        .map(|monitor| monitor.work_area().size);
    let mut desktop = state.lock().map_err(|_| "状态锁失败")?;
    ensure(&window, &desktop, generation)?;
    if serde_json::to_vec(&layout)
        .map_err(|error| error.to_string())?
        .len()
        > 16000
    {
        return Err("布局诊断过大".into());
    }
    let dpr = layout["dpr"].as_f64().ok_or("页面像素比例无效")?;
    let ui_scale = preferences::requested_ui_scale(&layout, desktop.preferences.ui_scale)?;
    if ui_scale != desktop.preferences.ui_scale {
        return Err("界面大小报告已过期".into());
    }
    let size = scaled_minimum(
        dpr,
        window.scale_factor().map_err(|error| error.to_string())?,
        ui_scale,
    )
    .ok_or("页面像素比例无效")?;
    let minimum = MainMinimum {
        hwnd: desktop.hwnd,
        generation,
        size: work
            .map(|work| fit_minimum_to_work_area(size, inner, outer, work))
            .unwrap_or(size),
    };
    let recalibrate = desktop.minimum_size != Some(minimum);
    desktop.layout = layout;
    // Reserve this calibration before releasing the lock so duplicate layout
    // reports cannot enqueue competing resizes. Never hold Runtime across native
    // window calls: their synchronous window events may also need that lock.
    desktop.minimum_size = Some(minimum);
    drop(desktop);
    if recalibrate {
        let result = (|| -> Result<(), String> {
            // Ordinary resize reports only update diagnostics. Negotiate once per
            // HWND/DPI/text scale and only correct an undersized restored window.
            let constraint = if cfg!(target_os = "windows") {
                // Tao omits hidden frame extents for undecorated windows. Our
                // transparent HWND still has non-client pixels: include them in
                // the track constraint instead of correcting every resize.
                framed_minimum(
                    minimum.size,
                    inner,
                    window.outer_size().map_err(|error| error.to_string())?,
                )
            } else {
                minimum.size
            };
            window
                .set_min_size(Some(constraint))
                .map_err(|error| error.to_string())?;
            if let Some(corrected) = minimum.correction(inner) {
                let correction = if cfg!(target_os = "windows") {
                    framed_minimum(
                        corrected,
                        inner,
                        window.outer_size().map_err(|error| error.to_string())?,
                    )
                } else {
                    corrected
                };
                window
                    .set_size(correction)
                    .map_err(|error| error.to_string())?;
                native::fit_main(&window, None)?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            if let Ok(mut desktop) = state.lock() {
                if desktop.minimum_size == Some(minimum) {
                    desktop.minimum_size = None;
                }
            }
            return Err(error);
        }
    }
    diagnostics(&app);
    Ok(())
}
pub(crate) fn remember_native_position(app: &AppHandle, position: tauri::PhysicalPosition<i32>) {
    if let Ok(mut desktop) = app.state::<Runtime>().lock() {
        if desktop.maintenance {
            return;
        }
        desktop.preferences.bubble_position = Some(position);
        if let Ok(bytes) = serde_json::to_vec(&desktop.preferences) {
            if let Err(error) = desktop.disk.write_atomic("catch-preferences.json", &bytes) {
                drop(desktop);
                report(app, format!("窗口位置尚未保存：{error}"));
            }
        }
    }
}
#[tauri::command]
fn save_preferences(
    window: WebviewWindow,
    state: State<Runtime>,
    generation: u64,
    preferences: Value,
) -> Result<(), String> {
    let desktop = state.lock().map_err(|_| "状态锁失败")?;
    ensure(&window, &desktop, generation)?;
    let pinned = preferences["pinned"].as_bool().ok_or("置顶设置无效")?;
    let ui_scale = preferences::requested_ui_scale(&preferences, desktop.preferences.ui_scale)?;
    let previous_pinned = desktop.preferences.pinned;
    drop(desktop);
    window
        .set_always_on_top(pinned)
        .map_err(|error| error.to_string())?;
    let result = (|| {
        let mut desktop = state.lock().map_err(|_| "状态锁失败")?;
        ensure(&window, &desktop, generation)?;
        // Preserve geometry updates that may have arrived during the native call.
        let next = Preferences {
            transparency: 0,
            pinned,
            ui_scale,
            ..desktop.preferences.clone()
        };
        preferences::save(desktop.disk.as_ref(), &next)?;
        desktop.preferences = next;
        Ok(())
    })();
    if result.is_err() {
        if let Err(error) = window.set_always_on_top(previous_pinned) {
            return Err(format!("保存窗口设置失败，恢复置顶状态失败：{error}"));
        }
    }
    result
}
#[tauri::command]
async fn pick_resources(
    window: WebviewWindow,
    state: State<'_, Runtime>,
    generation: u64,
    kind: Kind,
) -> Result<Vec<String>, String> {
    {
        let desktop = state.lock().map_err(|_| "状态锁失败")?;
        ensure(&window, &desktop, generation)?;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let picker =
            rfd::FileDialog::new()
                .set_parent(&window)
                .set_title(if kind == Kind::Folder {
                    "关联文件夹"
                } else {
                    "关联文件"
                });
        let paths = if kind == Kind::Folder {
            picker.pick_folder().map(|path| vec![path])
        } else {
            picker.pick_files()
        };
        Ok(paths
            .unwrap_or_default()
            .into_iter()
            .map(|path| path.to_string_lossy().to_string())
            .collect())
    })
    .await
    .map_err(|error| error.to_string())?
}
#[tauri::command]
async fn classify_resource(
    window: WebviewWindow,
    state: State<'_, Runtime>,
    generation: u64,
    path: String,
) -> Result<Kind, String> {
    {
        let desktop = state.lock().map_err(|_| "状态锁失败")?;
        ensure(&window, &desktop, generation)?;
    }
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::metadata(path)
            .map(|meta| {
                if meta.is_dir() {
                    Kind::Folder
                } else {
                    Kind::File
                }
            })
            .map_err(|_| "找不到这份资料".into())
    })
    .await
    .map_err(|error| error.to_string())?
}
#[tauri::command]
async fn open_resource(
    window: WebviewWindow,
    state: State<'_, Runtime>,
    generation: u64,
    owner: Owner,
    id: String,
) -> Result<(), String> {
    let resource = {
        let desktop = state.lock().map_err(|_| "状态锁失败")?;
        ensure(&window, &desktop, generation)?;
        desktop
            .service
            .resource_for_open(&owner, &id)
            .map_err(|error| error.message)?
    };
    tauri::async_runtime::spawn_blocking(move || {
        if resource.kind != Kind::Web && !std::path::Path::new(&resource.target).exists() {
            return Err("找不到这份资料，可以在操作菜单中重新定位".into());
        }
        native::open(&resource.target)
    })
    .await
    .map_err(|error| error.to_string())?
}
#[tauri::command]
fn quit(
    window: WebviewWindow,
    app: AppHandle,
    state: State<Runtime>,
    generation: u64,
) -> Result<(), String> {
    {
        let desktop = state.lock().map_err(|_| "状态锁失败")?;
        ensure(&window, &desktop, generation)?;
    }
    request_exit(&app, false)
}
pub(crate) fn report(app: &AppHandle, error: String) {
    let _ = app.emit_to("main", "catch:error", &error);
    eprintln!("{error}");
}
pub(crate) fn interrupt(app: &AppHandle, reason: &str) {
    let result = app
        .state::<Runtime>()
        .lock()
        .map_err(|_| "状态锁失败".to_string())
        .and_then(|mut desktop| {
            if desktop.maintenance {
                return Err("恢复尚未完成，已停止写入".into());
            }
            desktop
                .service
                .interrupt(clock::now(), reason)
                .map_err(|error| error.message)
        });
    if let Err(error) = result {
        report(app, error);
    }
    emit_state(app);
    native::redraw(app);
}
fn emit_state(app: &AppHandle) {
    if let Ok(desktop) = app.state::<Runtime>().lock() {
        let _ = app.emit_to("main", "catch:state", desktop.service.snapshot());
    }
    companion::publish(app);
}
pub(crate) fn presentation(
    app: &AppHandle,
) -> (
    catch_core::growth::Plant,
    u8,
    Option<catch_core::tracking::Status>,
) {
    let desktop = app.state::<Runtime>();
    let Ok(desktop) = desktop.lock() else {
        return (Default::default(), 0, None);
    };
    let status = desktop.service.display_status();
    let growth = growth_view(&desktop, clock::now()).ok();
    (
        growth.as_ref().map(|view| view.plant).unwrap_or_default(),
        growth.map(|view| view.stage).unwrap_or(0),
        status,
    )
}
pub(crate) fn request_exit(app: &AppHandle, confirm: bool) -> Result<(), String> {
    if app
        .state::<Runtime>()
        .lock()
        .map_err(|_| "状态锁失败")?
        .maintenance
    {
        EXITING.store(true, Ordering::SeqCst);
        native::destroy(app);
        app.exit(0);
        return Ok(());
    }
    if confirm && app.get_webview_window("main").is_some() {
        let _ = app.emit_to("main", "catch:request-quit", ());
        return Ok(());
    }
    let running = app
        .state::<Runtime>()
        .lock()
        .map_err(|_| "状态锁失败")?
        .service
        .snapshot()
        .tracking
        .current()
        .is_some();
    if confirm && running && !native::confirm_quit() {
        return Ok(());
    }
    let state = app.state::<Runtime>();
    let mut desktop = state.lock().map_err(|_| "状态锁失败")?;
    if desktop.maintenance {
        drop(desktop);
        EXITING.store(true, Ordering::SeqCst);
        native::destroy(app);
        app.exit(0);
        return Ok(());
    }
    desktop
        .service
        .interrupt(clock::now(), "quit")
        .map_err(|error| error.message)?;
    desktop
        .service
        .checkpoint(clock::now())
        .map_err(|error| error.message)?;
    desktop.disk.write_atomic(
        "catch-preferences.json",
        &serde_json::to_vec(&desktop.preferences).map_err(|error| error.to_string())?,
    )?;
    drop(desktop);
    EXITING.store(true, Ordering::SeqCst);
    native::destroy(app);
    app.exit(0);
    Ok(())
}
pub(crate) fn expand(app: &AppHandle) {
    // Destroyed WebViews can remain registered briefly after their owner closes.
    if companion::is_open(app) {
        let _ = app.emit_to("companion", "catch:companion-request-expand", ());
        return;
    }
    let (generation, preferences) = {
        let state = app.state::<Runtime>();
        let Ok(mut desktop) = state.lock() else {
            return;
        };
        match desktop.view.begin_open() {
            Ok(Some(generation)) => (generation, desktop.preferences.clone()),
            Ok(None) => {
                drop(desktop);
                if let Some(main) = app.get_webview_window("main") {
                    let _ = main.show();
                    let _ = main.set_focus();
                }
                return;
            }
            Err(error) => {
                report(app, error);
                return;
            }
        }
    };
    let handle = app.clone();
    std::thread::spawn(move || {
        let mut builder = tauri::WebviewWindowBuilder::new(
            &handle,
            "main",
            tauri::WebviewUrl::App("index.html".into()),
        )
        .title("Catch · 本地预览")
        .inner_size(preferences.width, preferences.height)
        .min_inner_size(MIN_CONTENT_WIDTH, 300.)
        .decorations(false)
        .transparent(true)
        .visible(false)
        .always_on_top(preferences.pinned)
        .devtools(false)
        .on_navigation(|url| {
            url.host_str() == Some("tauri.localhost")
                || (cfg!(debug_assertions)
                    && url.host_str() == Some("127.0.0.1")
                    && url.port() == Some(1431))
        });
        builder = builder.center();
        match builder.build() {
            Ok(main) => {
                if let Some(position) = native::position(&handle).or(preferences.bubble_position) {
                    let scale = main.scale_factor().unwrap_or(1.);
                    let _ = native::fit_main(
                        &main,
                        Some(tauri::PhysicalPosition::new(
                            position.x
                                - (main
                                    .inner_size()
                                    .map(|size| size.width as i32)
                                    .unwrap_or((preferences.width * scale).round() as i32)
                                    - native::surface_side(scale))
                                    / 2,
                            position.y,
                        )),
                    );
                } else {
                    let _ = native::fit_main(&main, preferences.main_position);
                }
                if let Ok(mut desktop) = handle.state::<Runtime>().lock() {
                    desktop.hwnd = main.hwnd().map(|hwnd| hwnd.0 as isize).unwrap_or(0);
                }
                let main_hwnd = main.hwnd().map(|hwnd| hwnd.0 as isize).unwrap_or(0);
                let closing = handle.clone();
                main.on_window_event(move |event| {
                    if let tauri::WindowEvent::Moved(position) = event {
                        if let Ok(mut desktop) = closing.state::<Runtime>().lock() {
                            if desktop.hwnd == main_hwnd
                                && !desktop.maintenance
                                && desktop.view.phase() == Phase::Expanded
                            {
                                desktop.preferences.main_position = Some(*position);
                            }
                        }
                    }
                    if matches!(
                        event,
                        tauri::WindowEvent::Moved(_)
                            | tauri::WindowEvent::ScaleFactorChanged { .. }
                    ) {
                        // A same-DPI monitor move can still change the available work area.
                        let _ = closing.emit_to("main", "catch:request-layout", ());
                    }
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        if !EXITING.load(Ordering::SeqCst) {
                            api.prevent_close();
                            let _ = closing.emit_to("main", "catch:request-collapse", ());
                        }
                    }
                });
                let timeout = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(15));
                    let expired = timeout
                        .state::<Runtime>()
                        .lock()
                        .is_ok_and(|mut desktop| desktop.view.failed_open(generation));
                    if expired {
                        if let Some(main) = timeout.get_webview_window("main") {
                            let _ = main.destroy();
                        }
                        let _ = native::show(&timeout, None);
                        report(&timeout, "界面打开超时，草稿已保留；点击植物可重试".into());
                    }
                });
            }
            Err(error) => {
                if let Ok(mut desktop) = handle.state::<Runtime>().lock() {
                    desktop.view.failed_open(generation);
                }
                report(&handle, error.to_string());
            }
        }
    });
}
fn diagnostics(app: &AppHandle) {
    if let Ok(desktop) = app.state::<Runtime>().lock() {
        if desktop.maintenance {
            return;
        }
        let windows:Vec<Value>=app.webview_windows().iter().map(|(label,window)|json!({"label":label,"visible":window.is_visible().ok(),"innerSize":window.inner_size().ok(),"scaleFactor":window.scale_factor().ok()})).collect();
        let data = json!({"pid":std::process::id(),"generation":desktop.view.generation(),"phase":desktop.view.phase(),"webviews":windows,"native":native::position(app),"layout":desktop.layout,"time":clock::now()});
        let _ = desktop.disk.write_atomic(
            "window-diagnostics.json",
            &serde_json::to_vec_pretty(&data).unwrap_or_default(),
        );
    }
}
fn main() {
    let app=tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app,_,_|expand(app)))
        .invoke_handler(tauri::generate_handler![boot,execute,stash_ui,view_painted,collapse,save_preferences,report_layout,pick_resources,classify_resource,open_resource,quit,data_safety::backup_status,data_safety::create_backup,data_safety::export_backup,data_safety::restore_backup,data_safety::open_data_directory,reminders::reminder_state,reminders::reminder_settings,reminders::reminder_action,companion::companion_load,companion::companion_save,companion::companion_boot,companion::companion_action,companion::companion_ready,companion::companion_close,companion::companion_open_main,companion::companion_move,companion::companion_quit,companion::companion_convert])
        .setup(|app|{
            let directory=std::env::var_os("CATCH_DATA_DIR").map(PathBuf::from).unwrap_or(app.path().app_data_dir()?);std::fs::create_dir_all(&directory)?;let directory=std::fs::canonicalize(directory)?;
            if directory.file_name().is_some_and(|name|name.to_string_lossy().eq_ignore_ascii_case("float-todo")){return Err("请使用 Catch 的独立数据目录".into());}
            let lock=ProfileLock::acquire(&directory).map_err(std::io::Error::other)?;let disk:Arc<dyn Disk>=Arc::new(FileDisk::new(&directory).map_err(std::io::Error::other)?);
            let now=clock::now();let day=clock::day(now);let id=uuid::Uuid::new_v4().to_string();let isolated=std::env::var_os("CATCH_DATA_DIR").is_some();data_safety::startup(&directory,isolated,now,&day,&id).map_err(|error|std::io::Error::other(format!("{error}；数据目录：{}",directory.display())))?;let service=Service::open(disk.clone(),Context{now,local_day:&day,new_id:&id}).map_err(|error|std::io::Error::other(error.message))?;
            let view=Session::open(disk.clone()).map_err(std::io::Error::other)?;let preferences=preferences::load(disk.as_ref()).map_err(std::io::Error::other)?;
            let isolated=std::env::var_os("CATCH_DATA_DIR").is_some();
            app.manage(Mutex::new(Desktop{directory,maintenance:false,service,view,disk,preferences,hwnd:0,day,_lock:lock,isolated,layout:Value::Null,minimum_size:None}));
            reminders::install(app.handle()).map_err(std::io::Error::other)?;
            companion::install(app.handle()).map_err(std::io::Error::other)?;
            if let Err(error)=tray::install(app.handle()){report(app.handle(),format!("系统托盘未就绪：{error}"));}
            native::install(app.handle()).map_err(std::io::Error::other)?;
            if let Some(mode)=companion::acceptance_mode(){companion::open(app.handle(),&mode);}else{expand(app.handle());}
            let handle=app.handle().clone();std::thread::spawn(move||{let mut ticks=0;while !EXITING.load(Ordering::SeqCst){std::thread::sleep(Duration::from_secs(1));if EXITING.load(Ordering::SeqCst){break;}ticks+=1;let now=clock::now();let day=clock::day(now);
                let result=(||->Result<Value,String>{let state=handle.state::<Runtime>();let mut desktop=state.lock().map_err(|_|"状态锁失败")?;
                    if desktop.maintenance{return Err("恢复尚未完成，已停止后台写入，请重启".into());}let mut publish=false;
                    if desktop.day!=day{publish|=desktop.service.refresh_recurrences(&day).map_err(|error|error.message)?;desktop.day=day.clone();}
                    // Running checkpoints advance the authoritative revision,
                    // so publish them. Paused/idle profiles need no checkpoint
                    // or periodic full snapshot.
                    if ticks%30==0 && desktop.service.display_status()==Some(catch_core::tracking::Status::Running){desktop.service.checkpoint(now).map_err(|error|error.message)?;publish=true;}
                    let(start,end)=clock::bounds(&day)?;let celebrate=if companion::growth_enabled(&handle){desktop.service.observe_growth(DayBounds{day:&day,start,end},now).map_err(|error|error.message)?}else{false};
                    if publish || celebrate{let _=handle.emit_to("main","catch:state",desktop.service.snapshot());}
                    Ok(json!({"now":now,"growth":growth_view(&desktop,now)?,"celebrate":celebrate}))})();
                match result{Ok(tick)=>{let _=handle.emit_to("main","catch:tick",tick);},Err(error)=>{emit_state(&handle);report(&handle,error);}}
                if let Err(error)=reminders::tick(&handle){report(&handle,error);}
                companion::tick(&handle);
                native::redraw(&handle);
            }});Ok(())
        }).build(tauri::generate_context!()).unwrap_or_else(|error| {rfd::MessageDialog::new().set_title("Catch 数据未打开").set_description(format!("{error}\n已停止写入，请保留数据目录与备份。Git回退不能替代数据恢复。")).set_level(rfd::MessageLevel::Error).show();std::process::exit(1)});
    app.run(|_app, event| {
        if let tauri::RunEvent::ExitRequested { api, .. } = event {
            if !EXITING.load(Ordering::SeqCst) {
                api.prevent_exit();
            }
        }
    });
}

#[cfg(test)]
mod window_size_tests {
    use super::{
        fit_minimum_to_work_area, framed_minimum, minimum_main_size, scaled_minimum, MainMinimum,
        Preferences,
    };
    #[test]
    fn application_scale_and_work_area_are_independent_of_system_dpi() {
        assert_eq!(
            scaled_minimum(1., 1., 150).unwrap(),
            tauri::PhysicalSize::new(390, 450)
        );
        assert_eq!(
            scaled_minimum(2.56, 2., 150).unwrap(),
            tauri::PhysicalSize::new(999, 900)
        );
        assert!(scaled_minimum(1., 1., 120).is_none());
        let size = fit_minimum_to_work_area(
            tauri::PhysicalSize::new(999, 900),
            tauri::PhysicalSize::new(600, 600),
            tauri::PhysicalSize::new(626, 615),
            tauri::PhysicalSize::new(800, 700),
        );
        assert_eq!(size, tauri::PhysicalSize::new(774, 685));
        assert_eq!(
            framed_minimum(
                size,
                tauri::PhysicalSize::new(600, 600),
                tauri::PhysicalSize::new(626, 615)
            ),
            tauri::PhysicalSize::new(800, 700)
        );
    }
    #[test]
    fn minimum_width_preserves_css_content_at_dpi_and_text_scales() {
        assert_eq!(
            minimum_main_size(1., 1.).unwrap(),
            tauri::PhysicalSize::new(260, 300)
        );
        assert_eq!(
            minimum_main_size(2., 2.).unwrap(),
            tauri::PhysicalSize::new(520, 600)
        );
        assert_eq!(
            minimum_main_size(2.56, 2.).unwrap(),
            tauri::PhysicalSize::new(666, 600)
        );
    }
    #[test]
    fn invalid_pixel_ratios_are_rejected() {
        for value in [f64::NAN, f64::INFINITY, 0., -1., 100.] {
            assert!(minimum_main_size(value, 1.).is_none());
            assert!(minimum_main_size(1., value).is_none());
        }
    }
    #[test]
    fn constraints_are_cached_per_window_and_physical_minimum() {
        let minimum = MainMinimum {
            hwnd: 1,
            generation: 1,
            size: minimum_main_size(2.56, 2.).unwrap(),
        };
        assert_eq!(
            minimum,
            MainMinimum {
                hwnd: 1,
                generation: 1,
                size: minimum_main_size(2.56, 2.).unwrap()
            }
        );
        assert_ne!(
            minimum,
            MainMinimum {
                generation: 2,
                ..minimum
            }
        );
        assert_ne!(minimum, MainMinimum { hwnd: 2, ..minimum });
        assert_ne!(
            minimum,
            MainMinimum {
                size: minimum_main_size(2., 2.).unwrap(),
                ..minimum
            }
        );
        assert_eq!(minimum.correction(tauri::PhysicalSize::new(666, 600)), None);
        assert_eq!(minimum.correction(tauri::PhysicalSize::new(700, 800)), None);
        assert_eq!(
            minimum.correction(tauri::PhysicalSize::new(665, 800)),
            Some(tauri::PhysicalSize::new(666, 800))
        );
        assert_eq!(
            minimum.correction(tauri::PhysicalSize::new(700, 599)),
            Some(tauri::PhysicalSize::new(700, 600))
        );
    }
    #[test]
    fn undecorated_track_size_includes_actual_non_client_extents() {
        let size = tauri::PhysicalSize::new(666, 600);
        assert_eq!(
            framed_minimum(
                size,
                tauri::PhysicalSize::new(820, 1400),
                tauri::PhysicalSize::new(846, 1415)
            ),
            tauri::PhysicalSize::new(692, 615)
        );
        assert_eq!(
            framed_minimum(
                size,
                tauri::PhysicalSize::new(820, 1400),
                tauri::PhysicalSize::new(820, 1400)
            ),
            size
        );
        assert_eq!(
            framed_minimum(
                size,
                tauri::PhysicalSize::new(820, 1400),
                tauri::PhysicalSize::new(800, 1380)
            ),
            size
        );
    }
    #[test]
    fn default_width_and_saved_narrow_width_are_not_globally_scaled() {
        assert_eq!(Preferences::default().width, 320.);
        assert_eq!(
            Preferences {
                width: 260.,
                ..Preferences::default()
            }
            .validated()
            .width,
            260.
        );
        assert_eq!(
            Preferences {
                width: 100.,
                ..Preferences::default()
            }
            .validated()
            .width,
            260.
        );
    }
}
