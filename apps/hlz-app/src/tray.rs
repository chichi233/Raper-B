//! 托盘图标与右键菜单：显示当前状态、启停听写、录音提示条与开机自启动开关。
//! 菜单文案与旧版 Python 托盘保持一致（听写/设置/退出等）。

use crate::AppCtx;
use std::sync::OnceLock;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Runtime};

pub const TRAY_ID: &str = "hlz-main-tray";

const ID_STATUS: &str = "status";
const ID_TOGGLE: &str = "toggle";
const ID_SETTINGS: &str = "settings";
const ID_OVERLAY: &str = "overlay";
const ID_AUTOSTART: &str = "autostart";
const ID_QUIT: &str = "quit";

struct TrayMenu {
    status: MenuItem<tauri::Wry>,
    toggle: MenuItem<tauri::Wry>,
    overlay: CheckMenuItem<tauri::Wry>,
    autostart: CheckMenuItem<tauri::Wry>,
}

static MENU: OnceLock<TrayMenu> = OnceLock::new();
static LAST_TIP: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn status_text(paused: bool, running: bool, engine: &str, message: &str) -> String {
    if paused {
        "话痨熊 · 已停用".to_string()
    } else if !running {
        if message.is_empty() {
            "话痨熊 · 启动中…".to_string()
        } else {
            "话痨熊 · 启动失败".to_string()
        }
    } else if engine == "failed" {
        "话痨熊 · 引擎异常".to_string()
    } else {
        "话痨熊 · 听写就绪".to_string()
    }
}

#[allow(clippy::too_many_arguments)]
pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, ID_STATUS, "话痨熊 · 启动中…", false, None::<&str>)?;
    let toggle = MenuItem::with_id(app, ID_TOGGLE, "停用听写", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, ID_SETTINGS, "设置…", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let overlay = CheckMenuItem::with_id(app, ID_OVERLAY, "显示录音提示条", true, true, None::<&str>)?;
    let autostart = CheckMenuItem::with_id(app, ID_AUTOSTART, "开机自启动", true, false, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, ID_QUIT, "退出话痨熊", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&status, &toggle, &settings, &sep1, &overlay, &autostart, &sep2, &quit],
    )?;
    let _ = MENU.set(TrayMenu {
        status,
        toggle,
        overlay,
        autostart,
    });
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("话痨熊 · 按住热键说话")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu_event)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                show_settings(app);
            }
        })
        .build(app)?;
    Ok(())
}

fn show_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn on_menu_event(app: &AppHandle, event: tauri::menu::MenuEvent) {
    let id = event.id().as_ref().to_string();
    let ctx = app.state::<AppCtx>();
    match id.as_str() {
        ID_TOGGLE => {
            let now = ctx.shared.paused.load(std::sync::atomic::Ordering::SeqCst);
            crate::bridge::apply_paused(&ctx, !now);
        }
        ID_SETTINGS => show_settings(app),
        ID_OVERLAY => {
            let checked = MENU.get().map(|m| m.overlay.is_checked().unwrap_or(true)).unwrap_or(true);
            let new_val = !checked;
            if let Ok(mut s) = hlz_storage::load_settings(&ctx.paths.config_file()).map(|l| l.settings) {
                s.overlay = new_val;
                let _ = hlz_storage::save_settings(&ctx.paths.config_file(), &s);
                if !ctx.shared.paused.load(std::sync::atomic::Ordering::SeqCst) {
                    ctx.shared.reload.store(true, std::sync::atomic::Ordering::SeqCst);
                }
                let _ = app.emit("hlz://settings-changed", ());
            }
        }
        ID_AUTOSTART => {
            let checked = MENU.get().map(|m| m.autostart.is_checked().unwrap_or(false)).unwrap_or(false);
            let target = !checked;
            let result = if target {
                std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| {
                    hlz_platform::win::set_run_value(
                        hlz_platform::win::AUTOSTART_VALUE,
                        &format!("\"{}\" --autostart", exe.display()),
                    )
                })
            } else {
                hlz_platform::win::delete_run_value(hlz_platform::win::AUTOSTART_VALUE)
            };
            if result.is_ok() {
                if let Ok(mut s) = hlz_storage::load_settings(&ctx.paths.config_file()).map(|l| l.settings) {
                    s.autostart = target;
                    let _ = hlz_storage::save_settings(&ctx.paths.config_file(), &s);
                }
                if let Some(m) = MENU.get() {
                    let _ = m.autostart.set_checked(target);
                }
                let _ = app.emit("hlz://settings-changed", ());
            }
        }
        ID_QUIT => {
            ctx.shared.paused.store(true, std::sync::atomic::Ordering::SeqCst);
            ctx.shared.quit.store(true, std::sync::atomic::Ordering::SeqCst);
            app.exit(0);
        }
        _ => {}
    }
}

/// 服务线程每次循环后调用：同步状态、启停项文案和两个勾选项。
pub fn refresh<R: Runtime>(app: &AppHandle<R>, ctx: &AppCtx) {
    let Some(menu) = MENU.get() else { return };
    let s = &ctx.shared;
    let paused = s.paused.load(std::sync::atomic::Ordering::SeqCst);
    let running = s.running.load(std::sync::atomic::Ordering::SeqCst);
    let engine = s.engine_name();
    let msg = s.message();
    let text = status_text(paused, running, engine, &msg);
    if menu.status.text().ok().as_deref() != Some(text.as_str()) {
        let _ = menu.status.set_text(&text);
    }
    let toggle_text = if paused { "启用听写" } else { "停用听写" };
    if menu.toggle.text().ok().as_deref() != Some(toggle_text) {
        let _ = menu.toggle.set_text(toggle_text);
    }
    let cfg = hlz_storage::load_settings(&ctx.paths.config_file()).map(|l| l.settings).unwrap_or_default();
    let _ = menu.overlay.set_checked(cfg.overlay);
    let autostart_on = hlz_platform::win::run_value(hlz_platform::win::AUTOSTART_VALUE)
        .ok()
        .flatten()
        .is_some();
    let _ = menu.autostart.set_checked(autostart_on);
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let tip = if paused {
            "话痨熊 · 已停用（右键启用）".to_string()
        } else if running {
            format!("话痨熊 · 听写就绪（{}）", cfg.hotkey)
        } else if msg.is_empty() {
            "话痨熊 · 启动中…".to_string()
        } else {
            "话痨熊 · 启动失败（打开设置查看）".to_string()
        };
        let changed = LAST_TIP
            .lock()
            .map(|mut last| {
                if *last == tip {
                    false
                } else {
                    *last = tip.clone();
                    true
                }
            })
            .unwrap_or(true);
        if changed {
            let _ = tray.set_tooltip(Some(&tip));
        }
    }
}

/// 立即把菜单里「停用/启用听写」项切成指定状态（点击后马上反映，不等下一轮轮询）。
pub fn sync_paused(paused: bool) {
    if let Some(menu) = MENU.get() {
        let text = if paused { "启用听写" } else { "停用听写" };
        let _ = menu.toggle.set_text(text);
        let _ = menu.status.set_text(status_text(paused, false, "", ""));
    }
}
