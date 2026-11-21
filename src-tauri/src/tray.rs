use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub struct Tray {
    reminders: Mutex<MenuItem<tauri::Wry>>,
    pause: MenuItem<tauri::Wry>,
    resume: MenuItem<tauri::Wry>,
}
pub fn install(app: &AppHandle) -> Result<(), String> {
    let item = |id: &str, label: &str| {
        MenuItem::with_id(app, id, label, true, None::<&str>).map_err(|e| e.to_string())
    };
    let open = item("companion-open", "打开 Catch")?;
    let pause = item("companion-pause", "暂停当前事项")?;
    let resume = item("companion-resume", "继续最近暂停事项")?;
    let note = item("companion-note", "快速记录")?;
    let plant = item("companion-plant", "显示植物")?;
    let timer = item("companion-timer", "纯计时模式")?;
    let reminders = item("companion-reminders", "截止提醒：暂无待处理")?;
    let quit = item("companion-quit", "退出 Catch")?;
    let menu = Menu::with_items(
        app,
        &[
            &open, &pause, &resume, &note, &plant, &timer, &reminders, &quit,
        ],
    )
    .map_err(|e| e.to_string())?;
    let mut builder = TrayIconBuilder::with_id("catch")
        .tooltip("Catch")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| action(app, event.id.as_ref()))
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                super::expand(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app).map_err(|e| e.to_string())?;
    app.manage(Tray {
        reminders: Mutex::new(reminders),
        pause,
        resume,
    });
    refresh(app);
    Ok(())
}
fn action(app: &AppHandle, id: &str) {
    match id {
        "companion-open" => super::expand(app),
        "companion-note" => super::companion::open(app, "note"),
        "companion-reminders" => {
            super::reminders::open_panel(app);
        }
        "companion-pause" | "companion-resume" => {
            let (running, paused) = targets(app);
            let target = if id == "companion-pause" {
                running
            } else {
                paused
            };
            if let Some((target, _)) = target {
                super::companion::routed_action(
                    app,
                    if id == "companion-pause" {
                        "pause"
                    } else {
                        "resume"
                    },
                    &target,
                );
            }
        }
        "companion-plant" | "companion-timer" => {
            if let Err(e) = super::companion::set_variant(
                app,
                if id == "companion-plant" {
                    catch_app::companion_data::Variant::Plant
                } else {
                    catch_app::companion_data::Variant::Timer
                },
            ) {
                super::report(app, e);
            }
        }
        "companion-quit" => {
            if app.get_webview_window("companion").is_some() {
                let _ =
                    tauri::Emitter::emit_to(app, "companion", "catch:companion-request-quit", ());
            } else if let Err(e) = super::request_exit(app, true) {
                super::report(app, e);
            }
        }
        _ => {}
    }
}
pub fn reminders(app: &AppHandle, count: usize, fallback: bool) {
    let label = if count == 0 {
        "截止提醒：暂无待处理".into()
    } else {
        format!(
            "截止提醒：{count} 条待处理{}",
            if fallback {
                "（请在此查看）"
            } else {
                ""
            }
        )
    };
    if let Some(state) = app.try_state::<Tray>() {
        if let Ok(item) = state.reminders.lock() {
            let _ = item.set_text(&label);
        }
    }
    if let Some(tray) = app.tray_by_id("catch") {
        let _ = tray.set_tooltip(Some(if count == 0 {
            "Catch".into()
        } else {
            format!("Catch · {count} 条截止提醒待处理")
        }));
    }
}
type Target = Option<(String, String)>;
fn targets(app: &AppHandle) -> (Target, Target) {
    let s = app.state::<super::Runtime>();
    let Ok(s) = s.lock() else { return (None, None) };
    if s.maintenance {
        return (None, None);
    }
    let snapshot = s.service.snapshot();
    let rows = &snapshot.tracking.activities;
    let running = snapshot
        .tracking
        .current()
        .map(|m| (m.id.clone(), m.name.clone()));
    let selected = s
        .view
        .saved()
        .body
        .get("foregroundId")
        .and_then(serde_json::Value::as_str);
    let paused = if running.is_some() {
        None
    } else {
        rows.iter()
            .find(|m| {
                m.status == catch_core::tracking::Status::Paused && Some(m.id.as_str()) == selected
            })
            .or_else(|| {
                rows.iter()
                    .filter(|m| m.status == catch_core::tracking::Status::Paused)
                    .max_by_key(|matter| {
                        catch_core::tracking::timestamp(&matter.updated_at).unwrap_or(i64::MIN)
                    })
            })
            .map(|m| (m.id.clone(), m.name.clone()))
    };
    (running, paused)
}
pub fn refresh(app: &AppHandle) {
    let (running, paused) = targets(app);
    let Some(state) = app.try_state::<Tray>() else {
        return;
    };
    let _ = state.pause.set_enabled(running.is_some());
    let _ = state.resume.set_enabled(paused.is_some());
    let label = |verb: &str, target: &Target| {
        target
            .as_ref()
            .map(|(_, name)| format!("{verb}：{}", name.chars().take(18).collect::<String>()))
            .unwrap_or_else(|| format!("{verb}（无可用事项）"))
    };
    let _ = state.pause.set_text(label("暂停", &running));
    let _ = state.resume.set_text(label("继续", &paused));
}
