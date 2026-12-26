// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod appearance;
mod bridge;
mod tray;

use hlz_core::runtime::{run_service, ServiceOptions, ServiceShared};
use hlz_storage::DataPaths;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tauri::{Manager, WindowEvent};

/// 桌面外壳与命令桥共享的上下文：数据目录、核心服务开关、引擎端口。
#[derive(Clone)]
pub struct AppCtx {
    pub paths: DataPaths,
    pub shared: Arc<ServiceShared>,
    pub port: u16,
}

/// 核心服务监督循环：按 `paused` / `reload` / `quit` 三个开关反复启停 `run_service`。
/// 启动失败后不空转，等待用户改设置（触发 reload）或重新启用。
fn service_loop(ctx: Arc<AppCtx>) {
    let shared = ctx.shared.clone();
    let opts = ServiceOptions {
        port: ctx.port,
        check_hotkey: false,
        no_overlay: false,
        reuse_external: false,
        engine: None,
    };
    loop {
        if shared.quit.load(Ordering::SeqCst) {
            break;
        }
        if shared.paused.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(80));
            continue;
        }
        shared.reload.store(false, Ordering::SeqCst);
        let code = run_service(&ctx.paths, &opts, Some(shared.clone()));
        if shared.quit.load(Ordering::SeqCst) {
            break;
        }
        if code != 0 {
            // 启动失败：状态与原因由 run_service 写入 shared；等待一次重载/暂停/退出。
            while !shared.quit.load(Ordering::SeqCst)
                && !shared.reload.load(Ordering::SeqCst)
                && !shared.paused.load(Ordering::SeqCst)
            {
                std::thread::sleep(Duration::from_millis(120));
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let start_hidden = args.iter().any(|a| a == "--autostart" || a == "--minimized");

    // 外壳单实例锁：第二个实例直接退出，避免出现两个托盘图标。核心服务另有自己的锁。
    // 隔离 QA 可用 Local\ 作用域的环境变量单独命名一把锁，不影响正式用户默认互斥。
    let lock_name = std::env::var("HLZ_SHELL_INSTANCE")
        .ok()
        .filter(|name| name.starts_with("Local\\") && name.len() <= 80)
        .unwrap_or_else(|| "Local\\HlzDesktopShell".to_string());
    let _shell_lock = match hlz_platform::win::InstanceLock::acquire(&lock_name) {
        Ok(l) => l,
        Err(_) => return,
    };

    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf()));
    let paths = DataPaths::discover(None, exe_dir.as_deref());
    // TEST-ONLY (临时验证用，交付前还原)：允许本次调试避开旧版占用的 8477
    let port = hlz_core::default_engine_port();
    let ctx = Arc::new(AppCtx {
        paths,
        shared: Arc::new(ServiceShared::default()),
        port,
    });

    let app = tauri::Builder::default()
        .setup({
            let ctx = ctx.clone();
            move |app| {
                app.manage((*ctx).clone());
                if let Err(e) = tray::create_tray(app.handle()) {
                    eprintln!("[hlz-desktop] 创建托盘失败: {e}");
                }
                // 服务监督线程
                let svc_ctx = ctx.clone();
                std::thread::Builder::new()
                    .name("hlz-service-supervisor".into())
                    .spawn(move || service_loop(svc_ctx))
                    .expect("spawn service supervisor");
                // 托盘文案刷新线程（约 3 次/秒）
                let handle = app.handle().clone();
                let tray_ctx = ctx.clone();
                std::thread::Builder::new()
                    .name("hlz-tray-refresh".into())
                    .spawn(move || loop {
                        if tray_ctx.shared.quit.load(Ordering::SeqCst) {
                            break;
                        }
                        tray::refresh(&handle, &tray_ctx);
                        std::thread::sleep(Duration::from_millis(350));
                    })
                    .expect("spawn tray refresh");
                if let Some(w) = app.get_webview_window("main") {
                    // 首次显示前套用上次保存的材质，避免先闪一下默认皮肤。
                    let style = hlz_storage::load_settings(&ctx.paths.config_file())
                        .ok()
                        .and_then(|l| {
                            l.settings
                                .extra
                                .get("appearance")
                                .and_then(|v| v.as_str())
                                .map(str::to_owned)
                        })
                        .unwrap_or_else(|| appearance::DARK.to_string());
                    let _ = appearance::apply(&w, &style);
                    if !start_hidden {
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                }
                Ok(())
            }
        })
        .on_window_event(|window, event| {
            // 点右上角关闭 = 收进托盘；真正退出走托盘菜单或设置里的「退出」。
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            bridge::get_state,
            bridge::get_settings,
            bridge::save_settings,
            bridge::validate_hotkey,
            bridge::set_paused,
            bridge::toggle_dictation,
            bridge::reload_service,
            bridge::hide_window,
            bridge::win_minimize,
            bridge::win_toggle_maximize,
            bridge::win_is_maximized,
            bridge::set_appearance,
            bridge::quit_app,
            bridge::list_history,
            bridge::delete_history,
            bridge::clear_history,
            bridge::export_history,
            bridge::get_usage,
            bridge::get_hotwords,
            bridge::save_hotwords,
            bridge::list_resources,
            bridge::download_model,
            bridge::model_progress,
            bridge::download_engine,
            bridge::engine_progress,
            bridge::engine_health,
            bridge::diagnose,
            bridge::get_autostart_status,
            bridge::set_autostart,
            bridge::remove_legacy_autostart,
            bridge::effective_settings,
            bridge::test_translate,
            bridge::pick_sound_file,
            bridge::preview_sound,
            bridge::stop_preview_sound,
        ])
        .build(tauri::generate_context!())
        .expect("error while building 话痨熊");
    app.run(|handle, event| {
        if let tauri::RunEvent::ExitRequested { .. } = event {
            // 托盘模式下窗口隐藏不代表退出；显式退出由菜单/命令设置 quit 并调用 exit。
            let ctx = handle.state::<AppCtx>();
            if !ctx.shared.quit.load(Ordering::SeqCst) {
                // 仍然允许进程在系统注销/关机等场景退出，这里不拦截。
            }
        }
    });
}
