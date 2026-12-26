//! 可复用的 Windows 听写服务循环：CLI `listen` 与 Tauri 桌面外壳共用。
//!
//! 单进程协调器 + 独立工作线程（热键桥 / 输出 / 历史在 Coordinator 内）+ 独立引擎子进程。
//! 桌面外壳通过 [`ServiceShared`] 里的原子开关暂停、重载、退出，并读取当前阶段与引擎状态。
#![cfg(windows)]

use crate::coordinator::{default_target, Coordinator, Event, OutputSink, Phase, RoundFeedback, SystemSink};
use crate::dictation::{EngineTranscriber, Outcome, SystemAudio, Transcriber};
use crate::engine_supervisor::{EngineSupervisor, EngineState};
use hlz_pill::{Pill, PillState};
use hlz_storage::{ensure_runtime_dirs, load_hotwords, load_settings, DataPaths, HistoryDb};
use hlz_types::Settings;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// 阶段码 → 文本（与 [`Phase`] 一一对应，末尾 6 为未监听）。
pub const PHASE_NAMES: [&str; 7] = ["idle", "recording", "finalizing", "transcribing", "ready", "delivering", "stopped"];
/// 引擎码 → 文本。
pub const ENGINE_NAMES: [&str; 5] = ["stopped", "starting", "running", "reusing", "failed"];

/// 服务与控制端共享的状态与控制开关。全部字段线程安全。
#[derive(Default)]
pub struct ServiceShared {
    pub quit: AtomicBool,
    pub paused: AtomicBool,
    pub reload: AtomicBool,
    pub running: AtomicBool,
    pub phase: AtomicU8,
    pub engine: AtomicU8,
    pub message: Mutex<String>,
    pub last_text: Mutex<String>,
    pub hotkey: Mutex<String>,
}

impl ServiceShared {
    pub fn set_message(&self, text: impl Into<String>) {
        if let Ok(mut m) = self.message.lock() {
            *m = text.into();
        }
    }

    #[must_use]
    pub fn message(&self) -> String {
        self.message.lock().map(|m| m.clone()).unwrap_or_default()
    }

    #[must_use]
    pub fn last_text(&self) -> String {
        self.last_text.lock().map(|t| t.clone()).unwrap_or_default()
    }

    #[must_use]
    pub fn hotkey(&self) -> String {
        self.hotkey.lock().map(|t| t.clone()).unwrap_or_default()
    }

    pub fn set_hotkey(&self, value: &str) {
        if let Ok(mut t) = self.hotkey.lock() {
            *t = value.to_string();
        }
    }

    #[must_use]
    pub fn phase_code(&self) -> u8 {
        self.phase.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn engine_code(&self) -> u8 {
        self.engine.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn phase_name(&self) -> &'static str {
        PHASE_NAMES.get(self.phase_code() as usize).copied().unwrap_or("stopped")
    }

    #[must_use]
    pub fn engine_name(&self) -> &'static str {
        ENGINE_NAMES.get(self.engine_code() as usize).copied().unwrap_or("stopped")
    }
}

/// 服务运行参数。
#[derive(Clone, Debug)]
pub struct ServiceOptions {
    pub port: u16,
    pub check_hotkey: bool,
    pub no_overlay: bool,
    pub reuse_external: bool,
    pub engine: Option<PathBuf>,
}

fn phase_code(p: Phase) -> u8 {
    match p {
        Phase::Idle => 0,
        Phase::Recording => 1,
        Phase::Finalizing => 2,
        Phase::Transcribing => 3,
        Phase::Ready => 4,
        Phase::Delivering => 5,
    }
}

fn engine_code(s: EngineState) -> u8 {
    match s {
        EngineState::Stopped | EngineState::ManualRecovery => {
            if matches!(s, EngineState::ManualRecovery) {
                4
            } else {
                0
            }
        }
        EngineState::RunningManaged => 2,
        EngineState::ReusedExternal => 3,
        EngineState::Failed => 4,
    }
}

/// 真实系统反馈：录音成功后静音默认播放设备（记下原状态），结束时恢复并播放结束提示音。
/// 不碰麦克风采集本身；提示音顺序固定为「先响开始音、再静音」「先恢复、再响结束音」。
struct SystemFeedback {
    settings: Settings,
    mute: hlz_platform::desktop::MuteGuard,
}

impl RoundFeedback for SystemFeedback {
    fn on_recording_started(&self) {
        if self.settings.sound_enabled && !self.settings.sound.start.trim().is_empty() {
            hlz_platform::desktop::play_wav_async(&self.settings.sound.start);
        }
        if self.settings.mute.enabled && self.settings.mute.mode.eq_ignore_ascii_case("system") {
            self.mute.engage();
        }
    }

    fn on_recording_ended(&self) {
        self.mute.release();
        if self.settings.sound_enabled && !self.settings.sound.finish.trim().is_empty() {
            hlz_platform::desktop::play_wav_async(&self.settings.sound.finish);
        }
    }
}

/// 输出包装：先按原逻辑投递，再把结果文本/失败原因写进共享状态供界面展示。
struct TapSink {
    shared: Arc<ServiceShared>,
}

impl OutputSink for TapSink {
    fn deliver(&self, mode: &str, text: &str, target: Option<isize>) -> Result<(), String> {
        let result = SystemSink.deliver(mode, text, target);
        match &result {
            Ok(()) => {
                if let Ok(mut t) = self.shared.last_text.lock() {
                    *t = text.to_string();
                }
            }
            Err(e) => self.shared.set_message(format!("输出失败: {e}")),
        }
        result
    }
}

/// 运行一轮听写服务。返回进程退出码（0 正常/收到退出与暂停信号；非 0 为启动失败，原因写入 `shared.message`）。
pub fn run_service(paths: &DataPaths, opts: &ServiceOptions, shared: Option<Arc<ServiceShared>>) -> i32 {
    let shared = shared.unwrap_or_default();
    shared.running.store(false, Ordering::SeqCst);
    shared.phase.store(6, Ordering::SeqCst);
    let fail = |msg: String| -> i32 {
        eprintln!("[hlz] {msg}");
        shared.set_message(msg);
        shared.running.store(false, Ordering::SeqCst);
        shared.phase.store(6, Ordering::SeqCst);
        1
    };

    // 1) 单实例锁必须在读/写任何数据之前拿到；锁由 RAII 句柄持有，退出时自动释放。
    // 实例名隔离：只影响命名互斥体的名字，不改变锁的语义；正常启动仍用原固定名。
    let core_lock_name = std::env::var("HLZ_CORE_INSTANCE")
        .ok()
        .filter(|name| name.starts_with("Local\\") && name.len() <= 80)
        .unwrap_or_else(|| "Local\\HlzCoreListen".to_string());
    let lock = match hlz_platform::win::InstanceLock::acquire(&core_lock_name) {
        Ok(l) => l,
        Err(e) => return fail(e),
    };
    let loaded = match load_settings(&paths.config_file()) {
        Ok(l) => l,
        Err(e) => return fail(format!("读取配置失败: {e}")),
    };
    let settings = loaded.settings;
    for w in &loaded.warnings {
        eprintln!("[hlz] 配置告警: {w}");
    }
    shared.set_hotkey(&settings.hotkey);
    shared.set_message("");
    hlz_platform::win::install_ctrl_c_handler();
    let (mut listener, hotkey_rx) = match hlz_platform::win::HotkeyListener::start(&settings.hotkey, &settings.hotkey_mode) {
        Ok(pair) => pair,
        Err(e) => {
            drop(lock);
            return fail(e);
        }
    };
    if opts.check_hotkey {
        println!("ok: hotkey {} 可注册 (mode={})", settings.hotkey, settings.hotkey_mode);
        listener.stop();
        return 0;
    }
    let hotwords = load_hotwords(&paths.hotwords_file()).unwrap_or_default();
    let transcriber = match EngineTranscriber::from_settings(&settings, opts.port, &hotwords) {
        Ok(t) => Arc::new(t) as Arc<dyn Transcriber>,
        Err(e) => {
            listener.stop();
            return fail(format!("转写配置不可用: {e}"));
        }
    };
    if let Err(e) = ensure_runtime_dirs(paths) {
        listener.stop();
        return fail(format!("创建数据目录失败: {e}"));
    }
    // 2) 引擎守护：先校验/拉起引擎，再开历史库（避免引擎不可用时白建库）。
    let mut engine_sup = match EngineSupervisor::new(paths, opts.port, opts.reuse_external, opts.engine.clone()) {
        Ok(s) => s,
        Err(e) => {
            listener.stop();
            return fail(format!("引擎守护配置错误: {e}"));
        }
    };
    // 用户点选的模型优先；没选过就沿用清单顺序自动挑一个可用模型。
    if !settings.active_model.trim().is_empty() {
        engine_sup.set_selected_model(Some(settings.active_model.clone()));
    }
    shared.engine.store(1, Ordering::SeqCst);
    if let Err(e) = engine_sup.ensure_ready() {
        shared.engine.store(4, Ordering::SeqCst);
        listener.stop();
        return fail(format!("引擎不可用: {e}"));
    }
    shared.engine.store(engine_code(engine_sup.state()), Ordering::SeqCst);
    println!("ok: engine ready (state={:?}, port={})", engine_sup.state(), opts.port);
    let history = match HistoryDb::open(&paths.history_db()) {
        Ok(db) => Some(Arc::new(db)),
        Err(e) => {
            eprintln!("打开历史库失败（继续运行，不记录历史）: {e}");
            None
        }
    };
    let mut coord = Coordinator::new(
        settings.clone(),
        hotwords,
        Box::new(SystemAudio::default()),
        transcriber,
        Arc::new(TapSink { shared: Arc::clone(&shared) }),
        history,
        default_target,
    );
    let trig_tx = coord.trigger_sender();
    if let Err(e) = thread::Builder::new().name("hlz-hotkey-bridge".to_string()).spawn(move || {
        while let Ok(edge) = hotkey_rx.recv() {
            if trig_tx.send(Event::Trigger(edge)).is_err() {
                break;
            }
        }
    }) {
        listener.stop();
        engine_sup.stop();
        return fail(format!("创建热键桥线程失败: {e}"));
    }
    // 翻译热键（任意键，含单个修饰键如右 Shift）：单开一个轮询线程，只在启用翻译时运行。
    // 用 Option 持有；函数返回/暂停/重载时自动 Drop 停止线程。
    let _translate_watcher = if settings.translate.enabled {
        match hlz_platform::vk_from_name(&settings.translate.hotkey) {
            Some(vk) => {
                let (ttx, trx) = mpsc::channel();
                match hlz_platform::desktop::HeldKeyWatcher::start(vk, ttx) {
                    Ok(watcher) => {
                        let translate_tx = coord.trigger_sender();
                        let joined = thread::Builder::new().name("hlz-translate-key".to_string()).spawn(move || {
                            while let Ok(edge) = trx.recv() {
                                if translate_tx.send(Event::TranslateTrigger(edge)).is_err() {
                                    break;
                                }
                            }
                        });
                        match joined {
                            Ok(_) => Some(watcher),
                            Err(e) => {
                                eprintln!("[hlz] 翻译热键桥线程启动失败，翻译热键不可用: {e}");
                                None
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("[hlz] 翻译热键监听启动失败: {e}");
                        None
                    }
                }
            }
            None => {
                eprintln!("[hlz] 翻译热键 {} 无法识别，翻译热键不可用", settings.translate.hotkey);
                None
            }
        }
    } else {
        None
    };
    coord.set_feedback(Arc::new(SystemFeedback {
        settings: settings.clone(),
        mute: hlz_platform::desktop::MuteGuard::default(),
    }));
    coord.apply_history_keep();
    let overlay_enabled = settings.overlay && !opts.no_overlay;
    let pill = if overlay_enabled {
        match Pill::start(settings.overlay_margin) {
            Ok(p) => Some(p),
            Err(e) => {
                eprintln!("[hlz] 胶囊窗口不可用，继续无界面运行: {e}");
                None
            }
        }
    } else {
        None
    };
    shared.running.store(true, Ordering::SeqCst);
    shared.phase.store(0, Ordering::SeqCst);
    println!("ok: listen ready (热键 {}，模式 {}，注入 {})", settings.hotkey, settings.hotkey_mode, settings.inject);
    let mut display_level = 0.0f32;
    let mut last_phase = Phase::Idle;
    let mut esc_latched = false;
    loop {
        if shared.quit.load(Ordering::SeqCst) || shared.paused.load(Ordering::SeqCst) || shared.reload.load(Ordering::SeqCst) {
            break;
        }
        match coord.recv_timeout(Duration::from_millis(33)) {
            Ok(event) => coord.handle(event),
            Err(mpsc::RecvTimeoutError::Timeout) => coord.poll_capture(),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        // Esc：只在尚未提交给输出的阶段（录音 / 收尾 / 转写）作废本轮；按一次只触发一次。
        let esc = hlz_platform::win::escape_down();
        if esc && !esc_latched && coord.phase() != Phase::Idle {
            coord.cancel("Esc 取消");
        }
        esc_latched = esc;

        let now_phase = coord.phase();
        shared.phase.store(if now_phase == Phase::Idle { 0 } else { phase_code(now_phase) }, Ordering::SeqCst);
        if let Some(p) = &pill {
            if now_phase == Phase::Recording && last_phase != Phase::Recording {
                display_level = 0.0;
                p.show(PillState::Recording, 0);
            } else if matches!(now_phase, Phase::Finalizing | Phase::Transcribing)
                && !matches!(last_phase, Phase::Finalizing | Phase::Transcribing)
            {
                p.show(PillState::Transcribing, 0);
            } else if last_phase != Phase::Idle && now_phase == Phase::Idle {
                if let Some(err) = coord.take_last_error() {
                    let _ = coord.take_outcome();
                    shared.set_message(err.clone());
                    if err.starts_with("AUDIO_TOO_SHORT") || err.starts_with("AUDIO_SILENT") {
                        p.show(PillState::Warn, 1800);
                    } else if err.starts_with("Esc 取消") {
                        p.show(PillState::Cancel, 900);
                    } else {
                        p.show(PillState::Error, 2500);
                    }
                } else {
                    match coord.take_outcome() {
                        Some(Outcome::Done) => p.show(PillState::Ok, 600),
                        Some(Outcome::Empty) => p.show(PillState::Warn, 1800),
                        None => p.hide(),
                    }
                }
            }
        } else {
            if let Some(err) = coord.take_last_error() {
                shared.set_message(err);
            }
            let _ = coord.take_outcome();
        }
        if let Some(note) = coord.take_translate_error() {
            shared.set_message(format!("翻译失败，已输出原文: {note}"));
        }
        last_phase = now_phase;
        if let Some(p) = &pill {
            if coord.phase() == Phase::Recording {
                if let Some((bands, loud)) = coord.levels() {
                    display_level = loud;
                    p.set_level(loud);
                    p.set_bands(&bands);
                } else {
                    let target = (coord.peak_level() * 6.0).clamp(0.0, 1.0);
                    display_level = display_level * 0.55 + target * 0.45;
                    p.set_level(display_level);
                    p.set_bands(&[0.0; 5]);
                }
            }
        }
        if hlz_platform::win::ctrl_c_pressed() {
            break;
        }
    }
    // 3) 退出顺序：停接触发 → 作废未提交轮次 → 已提交投递限时收尾 → 胶囊 → 自建引擎 → 释放锁。
    shared.running.store(false, Ordering::SeqCst);
    listener.stop();
    coord.cancel("程序退出");
    let grace = Instant::now();
    while coord.phase() == Phase::Delivering && grace.elapsed() < Duration::from_millis(2000) {
        match coord.recv_timeout(Duration::from_millis(50)) {
            Ok(event) => coord.handle(event),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    drop(coord);
    drop(pill);
    engine_sup.stop();
    drop(engine_sup);
    shared.engine.store(0, Ordering::SeqCst);
    shared.phase.store(6, Ordering::SeqCst);
    drop(lock);
    0
}
