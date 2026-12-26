//! 听写协调器（方案 B 核心）：
//!
//! - `Core` 是唯一状态持有者：`Idle → Recording → Finalizing → Transcribing → Ready → Delivering → Idle`，
//!   每轮带单调 `epoch` 与持久 `session_id`；忙时触发一律忽略，不排队、不稍后重放。
//! - `Coordinator` 负责接线：采集在主循环（`AudioCapture`），转写与输出各走独立线程；
//!   转写带总截止时间（`CancelToken` 由看门狗触发）；输出线程串行执行剪贴板注入（含 800 ms 延迟恢复），
//!   在它返回前协调器保持 `Delivering`，因此第二个任务不会覆盖尚未恢复的剪贴板。
//! - 外部输出一旦开始，失败只能记为 `Unknown`（可能已部分或全部输出），绝不自动重试；
//!   只有明确发生在输出之前的错误（未知注入方式、目标窗口未知）才记 `Failed`。
//! - 历史记录以 `session_id` 幂等写入（`insert_for_session`），投递结果另行 `set_session_state`；
//!   进程重启不会补发任何未确认文字。

use crate::dictation::{AudioCapture, Outcome, Transcriber};
use crate::postprocess_transcript;
use hlz_engine::CancelToken;
use hlz_platform::TriggerEdge;
use hlz_storage::{HistoryDb, HistoryEntry};
use hlz_text::classify_audio;
use hlz_types::Settings;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// 单次转写总截止时间（含排队与读响应）。
pub const TRANSCRIBE_DEADLINE: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Recording,
    Finalizing,
    Transcribing,
    Ready,
    Delivering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    StartRecording,
    StopRecording,
    Ignore,
}

/// 外部输出的最终记账状态。只有 `Dispatched` 表示确认送达。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryStatus {
    Dispatched,
    /// 已开始外部输出后出错：可能已部分或全部送出，不能重试。
    Unknown,
    /// 明确在产生任何输出之前就失败。
    Failed,
}

impl DeliveryStatus {
    #[must_use]
    pub fn db_state(self) -> &'static str {
        match self {
            Self::Dispatched => "dispatched",
            Self::Unknown => "unknown",
            Self::Failed => "failed",
        }
    }

    #[must_use]
    pub fn from_result(result: &Result<(), String>) -> Self {
        match result {
            Ok(()) => Self::Dispatched,
            Err(e) => {
                // 这两类错误在平台层检查完参数、尚未产生任何外部输出。
                if e.starts_with("未知注入方式") || e.starts_with("目标窗口未知") {
                    Self::Failed
                } else {
                    Self::Unknown
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Session {
    pub session_id: String,
    pub epoch: u64,
    pub target: Option<isize>,
    pub started: Instant,
    pub recorded_ms: i64,
}

#[derive(Debug, Clone)]
pub struct DeliveryJob {
    pub epoch: u64,
    pub session_id: String,
    pub text: String,
    pub target: Option<isize>,
    pub mode: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AudioOutcome {
    Transcribe { epoch: u64, pcm: Vec<u8> },
    Rejected,
    Ignored,
}

/// 纯状态机：不碰磁盘、网络、线程，便于确定性测试。
pub struct Core {
    phase: Phase,
    epoch: u64,
    hold: bool,
    instance: String,
    session: Option<Session>,
    pending_text: Option<String>,
    last_error: Option<String>,
    last_outcome: Option<Outcome>,
    /// 当前这一轮是不是翻译（Esc 取消时据此区分）。
    translate_round: bool,
}

impl Core {
    #[must_use]
    pub fn new(hotkey_mode: &str, instance: &str) -> Self {
        Self {
            phase: Phase::Idle,
            epoch: 0,
            hold: hotkey_mode.eq_ignore_ascii_case("hold"),
            instance: instance.to_string(),
            session: None,
            pending_text: None,
            last_error: None,
            last_outcome: None,
            translate_round: false,
        }
    }

    /// 当前录音轮次是否为翻译触发的。
    #[must_use]
    pub fn is_translate_round(&self) -> bool {
        self.translate_round
    }

    #[must_use]
    pub fn phase(&self) -> Phase {
        self.phase
    }

    #[must_use]
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    #[must_use]
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    pub fn take_last_error(&mut self) -> Option<String> {
        self.last_error.take()
    }

    pub fn take_outcome(&mut self) -> Option<Outcome> {
        self.last_outcome.take()
    }

    /// 热键边沿：只有空闲时按下才开始；录音中按下（toggle）或松开（hold）停止；
    /// 其余阶段一律 `Ignore`（忙时忽略，不排队）。
    /// hold 模式下录音中再次按下（例如按住时键盘自动重复）不停止，只有松开才停止。
    pub fn on_trigger(&mut self, edge: TriggerEdge, target: Option<isize>) -> Command {
        self.on_trigger_kind(edge, target, false)
    }

    /// 翻译热键的边沿：与听写热键同一套录音状态机，但标记为翻译轮次，结束后不走转写、不写历史。
    pub fn on_translate_trigger(&mut self, edge: TriggerEdge, target: Option<isize>) -> Command {
        self.on_trigger_kind(edge, target, true)
    }

    fn on_trigger_kind(&mut self, edge: TriggerEdge, target: Option<isize>, translate: bool) -> Command {
        match (edge, self.phase) {
            (TriggerEdge::Down, Phase::Idle) => {
                self.epoch += 1;
                self.phase = Phase::Recording;
                self.translate_round = translate;
                let started = Instant::now();
                let nanos = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                self.session = Some(Session {
                    session_id: format!("{}-{}-{nanos:x}", self.instance, self.epoch),
                    epoch: self.epoch,
                    target,
                    started,
                    recorded_ms: 0,
                });
                self.pending_text = None;
                self.last_error = None;
                self.last_outcome = None;
                Command::StartRecording
            }
            (TriggerEdge::Down, Phase::Recording)
                if !self.hold && translate == self.translate_round =>
            {
                if let Some(s) = self.session.as_mut() {
                    s.recorded_ms = s.started.elapsed().as_millis() as i64;
                }
                self.phase = Phase::Finalizing;
                Command::StopRecording
            }
            (TriggerEdge::Up, Phase::Recording)
                if self.hold && translate == self.translate_round =>
            {
                if let Some(s) = self.session.as_mut() {
                    s.recorded_ms = s.started.elapsed().as_millis() as i64;
                }
                self.phase = Phase::Finalizing;
                Command::StopRecording
            }
            _ => Command::Ignore,
        }
    }

    pub fn on_capture_start_failed(&mut self, err: &str) {
        self.phase = Phase::Idle;
        self.session = None;
        self.last_error = Some(format!("录音启动失败: {err}"));
    }

    pub fn on_capture_stop_failed(&mut self, err: &str) {
        self.phase = Phase::Idle;
        self.session = None;
        self.last_error = Some(format!("录音停止失败: {err}"));
    }

    /// 采集端自行停下（到达 110 秒上限或录音流出错）：与热键停止等价，进入 `Finalizing`。
    /// 只在 `Recording` 生效；其它阶段返回 `Ignore`，迟到的轮询不会影响新一轮。
    pub fn on_capture_ended(&mut self) -> Command {
        if self.phase != Phase::Recording {
            return Command::Ignore;
        }
        if let Some(s) = self.session.as_mut() {
            s.recorded_ms = s.started.elapsed().as_millis() as i64;
        }
        self.phase = Phase::Finalizing;
        Command::StopRecording
    }

    /// `Finalizing` 阶段拿到 PCM：原声判定通过才进入 `Transcribing`。
    pub fn on_audio_ready(&mut self, pcm: Vec<u8>) -> AudioOutcome {
        if self.phase != Phase::Finalizing {
            return AudioOutcome::Ignored;
        }
        if let Some(code) = classify_audio(&pcm) {
            self.phase = Phase::Idle;
            self.session = None;
            self.last_error = Some(code.to_string());
            return AudioOutcome::Rejected;
        }
        self.phase = Phase::Transcribing;
        AudioOutcome::Transcribe { epoch: self.epoch, pcm }
    }

    /// 转写线程回报：只接受当前 epoch 且处于 `Transcribing` 的结果，迟到一律丢弃。
    /// 成功且非空时进入 `Ready` 并返回 `(epoch, text)`。
    pub fn on_transcribe(&mut self, epoch: u64, result: Result<String, String>) -> Option<(u64, String)> {
        if epoch != self.epoch || self.phase != Phase::Transcribing {
            return None;
        }
        match result {
            Ok(text) => {
                if text.trim().is_empty() {
                    self.phase = Phase::Idle;
                    self.session = None;
                    self.last_outcome = Some(Outcome::Empty);
                    self.translate_round = false;
                    return None;
                }
                self.phase = Phase::Ready;
                self.pending_text = Some(text.clone());
                Some((epoch, text))
            }
            Err(e) => {
                self.phase = Phase::Idle;
                self.session = None;
                self.last_error = Some(format!("转写失败: {e}"));
                self.translate_round = false;
                None
            }
        }
    }

    /// `Ready → Delivering`，取走待投递文本。只允许成功一次。
    pub fn begin_delivery(&mut self) -> Option<DeliveryJob> {
        if self.phase != Phase::Ready {
            return None;
        }
        let text = self.pending_text.take()?;
        let session = self.session.clone()?;
        self.phase = Phase::Delivering;
        Some(DeliveryJob { epoch: self.epoch, session_id: session.session_id, text, target: session.target, mode: String::new() })
    }

    /// 输出线程回报：epoch 不符则忽略；否则回到 `Idle` 并返回要写回库的 `(session_id, status)`。
    pub fn on_delivery(&mut self, epoch: u64, status: DeliveryStatus) -> Option<(String, DeliveryStatus)> {
        if epoch != self.epoch || self.phase != Phase::Delivering {
            return None;
        }
        let session_id = self.session.take().map(|s| s.session_id)?;
        self.phase = Phase::Idle;
        self.pending_text = None;
        self.translate_round = false;
        match status {
            DeliveryStatus::Dispatched => {
                self.last_outcome = Some(Outcome::Done);
                self.last_error = None;
            }
            DeliveryStatus::Failed => {
                self.last_error = Some("文本注入失败（未产生输出）".to_string());
            }
            DeliveryStatus::Unknown => {
                self.last_error = Some("文本注入结果未知（可能已部分或全部输出），不会自动重试".to_string());
            }
        }
        Some((session_id, status))
    }

    /// 只有未提交的轮次（录音 / 收尾 / 转写中）可被 Esc、退出等作废；已进入投递的轮次无法撤回。
    #[must_use]
    pub fn is_cancellable(&self) -> bool {
        matches!(self.phase, Phase::Recording | Phase::Finalizing | Phase::Transcribing)
    }

    pub fn invalidate(&mut self, reason: &str) -> bool {
        if !self.is_cancellable() {
            return false;
        }
        self.epoch += 1; // 迟到的转写结果因 epoch 不符被丢弃
        self.phase = Phase::Idle;
        self.session = None;
        self.pending_text = None;
        // translate_round 保留到调用方处理完取消，再在这里复位无妨：取消后无人读它。
        self.last_error = Some(reason.to_string());
        true
    }
}

/// 运行时事件。
#[derive(Debug)]
pub enum Event {
    Trigger(TriggerEdge),
    /// 翻译热键（如右 Shift）的按下/松开。
    TranslateTrigger(TriggerEdge),
    Transcribed { epoch: u64, result: Result<String, String> },
    /// 翻译线程回报。`result` 是译文或失败原因；`original` 是原文（失败时用它回退）。
    Translated { epoch: u64, result: Result<String, String>, original: String },
    Delivered { epoch: u64, status: DeliveryStatus },
}

/// 每一轮录音（听写或翻译）开始/结束时的系统副作用：静音系统声音、播放提示音。
/// 默认实现什么都不做，单测不会改真实系统状态；只有运行时注入真实实现。
pub trait RoundFeedback: Send + Sync {
    fn on_recording_started(&self);
    fn on_recording_ended(&self);
}

/// 空实现：单测与无界面场景用。
pub struct SilentFeedback;

impl RoundFeedback for SilentFeedback {
    fn on_recording_started(&self) {}
    fn on_recording_ended(&self) {}
}

/// 文本输出端：绑定触发时的前台窗口。
pub trait OutputSink: Send + Sync {
    fn deliver(&self, mode: &str, text: &str, target: Option<isize>) -> Result<(), String>;
}

/// 真实输出：走平台层 `inject_text_bound`（先绑定目标窗口再输出）。
pub struct SystemSink;

impl OutputSink for SystemSink {
    fn deliver(&self, mode: &str, text: &str, target: Option<isize>) -> Result<(), String> {
        hlz_platform::inject_text_bound(mode, text, target)
    }
}

/// 默认目标窗口：Windows 取触发瞬间的前台窗口；0 或非 Windows 视为未知。
pub fn default_target() -> Option<isize> {
    #[cfg(windows)]
    {
        let h = hlz_platform::win::foreground_window();
        if h == 0 { None } else { Some(h) }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

struct OutputJob {
    epoch: u64,
    text: String,
    mode: String,
    target: Option<isize>,
}

/// 交给历史线程的写库任务。同一通道先进先出：先入库、后更新投递状态。
enum HistoryJob {
    Insert { session_id: String, entry: HistoryEntry },
    State { session_id: String, state: &'static str },
    Barrier(Sender<()>),
}

fn history_worker(db: Arc<HistoryDb>, rx: Receiver<HistoryJob>) {
    while let Ok(job) = rx.recv() {
        match job {
            HistoryJob::Insert { session_id, entry } => {
                if let Err(e) = db.insert_for_session(&session_id, &entry) {
                    eprintln!("[hlz] 历史入库失败: {e}");
                }
            }
            HistoryJob::State { session_id, state } => {
                if let Err(e) = db.set_session_state(&session_id, state) {
                    eprintln!("[hlz] 历史投递状态更新失败: {e}");
                }
            }
            HistoryJob::Barrier(ack) => {
                let _ = ack.send(());
            }
        }
    }
}

pub struct Coordinator {
    core: Core,
    settings: Settings,
    hotwords: Vec<String>,
    audio: Box<dyn AudioCapture>,
    transcriber: Arc<dyn Transcriber>,
    history: Option<Arc<HistoryDb>>,
    event_tx: Sender<Event>,
    event_rx: Receiver<Event>,
    deliver_tx: Sender<OutputJob>,
    history_tx: Option<Sender<HistoryJob>>,
    history_join: Option<std::thread::JoinHandle<()>>,
    cancel: Option<CancelToken>,
    deadline: Duration,
    target_fn: fn() -> Option<isize>,
    feedback: Arc<dyn RoundFeedback>,
    feedback_active: bool,
    last_translate_error: Option<String>,
}

impl Coordinator {
    pub fn new(
        settings: Settings,
        hotwords: Vec<String>,
        audio: Box<dyn AudioCapture>,
        transcriber: Arc<dyn Transcriber>,
        sink: Arc<dyn OutputSink>,
        history: Option<Arc<HistoryDb>>,
        target_fn: fn() -> Option<isize>,
    ) -> Self {
        let instance = format!("hlz-{}-{:x}", std::process::id(), timestamp_nanos());
        let core = Core::new(&settings.hotkey_mode, &instance);
        let (event_tx, event_rx) = mpsc::channel::<Event>();
        let (deliver_tx, deliver_rx) = mpsc::channel::<OutputJob>();
        let out_tx = event_tx.clone();
        let spawned = std::thread::Builder::new().name("hlz-output".to_string()).spawn(move || {
            while let Ok(job) = deliver_rx.recv() {
                let result = sink.deliver(&job.mode, &job.text, job.target);
                let status = DeliveryStatus::from_result(&result);
                if out_tx.send(Event::Delivered { epoch: job.epoch, status }).is_err() {
                    break;
                }
            }
        });
        if let Err(e) = spawned {
            eprintln!("[hlz] 输出线程启动失败: {e}");
        }
        // 启动时按保留期清一次过期历史；之后每次运行时设置变化也会再清。
        if let (Some(db), Some(cutoff)) = (history.as_ref(), hlz_storage::retention_cutoff(&settings.history_keep)) {
            match db.prune_older_than(&cutoff) {
                Ok(n) if n > 0 => eprintln!("[hlz] 已清理 {n} 条超过保留期的历史"),
                Ok(_) => {}
                Err(e) => eprintln!("[hlz] 清理过期历史失败: {e}"),
            }
        }
        // 历史写库走独立线程：SQLite 的锁等待不阻塞主循环与计时。
        let (history_tx, history_join) = match history.as_ref().map(Arc::clone) {
            Some(db) => {
                let (tx, rx) = mpsc::channel::<HistoryJob>();
                match std::thread::Builder::new().name("hlz-history".to_string()).spawn(move || history_worker(db, rx)) {
                    Ok(join) => (Some(tx), Some(join)),
                    Err(e) => {
                        eprintln!("[hlz] 历史线程启动失败，退回同步写库: {e}");
                        (None, None)
                    }
                }
            }
            None => (None, None),
        };
        Self {
            core,
            settings,
            hotwords,
            audio,
            transcriber,
            history,
            event_tx,
            event_rx,
            deliver_tx,
            history_tx,
            history_join,
            cancel: None,
            deadline: TRANSCRIBE_DEADLINE,
            target_fn,
            feedback: Arc::new(SilentFeedback),
            feedback_active: false,
            last_translate_error: None,
        }
    }

    /// 运行时热重载设置后调用：如果保留期变了，立刻清理过期历史。
    pub fn apply_history_keep(&self) {
        if let (Some(db), Some(cutoff)) = (self.history.as_ref(), hlz_storage::retention_cutoff(&self.settings.history_keep)) {
            match db.prune_older_than(&cutoff) {
                Ok(n) if n > 0 => eprintln!("[hlz] 已清理 {n} 条超过保留期的历史"),
                Ok(_) => {}
                Err(e) => eprintln!("[hlz] 清理过期历史失败: {e}"),
            }
        }
    }

    /// 注入每轮录音的真实系统反馈（静音、提示音）；只在运行时调用。
    pub fn set_feedback(&mut self, feedback: Arc<dyn RoundFeedback>) {
        self.feedback = feedback;
    }

    fn feedback_started(&mut self) {
        if !self.feedback_active {
            self.feedback_active = true;
            self.feedback.on_recording_started();
        }
    }

    fn feedback_ended(&mut self) {
        if self.feedback_active {
            self.feedback_active = false;
            self.feedback.on_recording_ended();
        }
    }

    #[must_use]
    pub fn trigger_sender(&self) -> Sender<Event> {
        self.event_tx.clone()
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Result<Event, mpsc::RecvTimeoutError> {
        self.event_rx.recv_timeout(timeout)
    }

    #[must_use]
    pub fn phase(&self) -> Phase {
        self.core.phase()
    }

    #[must_use]
    pub fn current_session_id(&self) -> Option<&str> {
        self.core.session().map(|s| s.session_id.as_str())
    }

    pub fn take_last_error(&mut self) -> Option<String> {
        self.core.take_last_error()
    }

    pub fn take_outcome(&mut self) -> Option<Outcome> {
        self.core.take_outcome()
    }

    /// 录音中的实时电平（五段频段 + 响度）；未在录音或设备不提供时返回 None。
    pub fn levels(&mut self) -> Option<([f32; 5], f32)> {
        if self.core.phase() == Phase::Recording {
            self.audio.band_levels()
        } else {
            None
        }
    }

    #[must_use]
    pub fn peak_level(&self) -> f32 {
        self.audio.peak_level()
    }

    /// 录音期间轮询采集端：到时长上限或录音流出错时自动进入收尾并转写已采集部分。
    /// 主循环在 `recv_timeout` 超时后调用；非 `Recording` 阶段什么都不做。
    pub fn poll_capture(&mut self) {
        if self.core.phase() != Phase::Recording {
            return;
        }
        let Some(cause) = self.audio.capture_ended() else {
            return;
        };
        if self.core.on_capture_ended() != Command::StopRecording {
            return;
        }
        let stopped = self.audio.stop();
        self.feedback_ended();
        match stopped {
            Ok(pcm) => {
                if cause == "limit" {
                    eprintln!("[hlz] 录音到达时长上限，已自动停止并转写已采集部分");
                }
                self.dispatch_audio(pcm);
            }
            Err(e) => self.core.on_capture_stop_failed(&e),
        }
    }

    /// 处理事件。转写与交付回报在对应工作线程里产生，这里永不同步等待它们。
    pub fn handle(&mut self, event: Event) {
        match event {
            Event::Trigger(edge) => {
                let target = if edge == TriggerEdge::Down && self.core.phase() == Phase::Idle {
                    (self.target_fn)()
                } else {
                    None
                };
                let command = self.core.on_trigger(edge, target);
                self.run_command(command);
            }
            Event::TranslateTrigger(edge) => {
                let target = if edge == TriggerEdge::Down && self.core.phase() == Phase::Idle {
                    (self.target_fn)()
                } else {
                    None
                };
                let command = self.core.on_translate_trigger(edge, target);
                self.run_command(command);
            }
            Event::Transcribed { epoch, result } => self.on_transcribed(epoch, result),
            Event::Translated { epoch, result, original } => self.on_translated(epoch, result, &original),
            Event::Delivered { epoch, status } => self.on_delivered(epoch, status),
        }
    }

    /// 执行状态机给出的录音指令；开始/停止成功时同步驱动系统反馈（静音、提示音）。
    fn run_command(&mut self, command: Command) {
        match command {
            Command::StartRecording => match self.audio.start() {
                Ok(()) => self.feedback_started(),
                Err(e) => self.core.on_capture_start_failed(&e),
            },
            Command::StopRecording => {
                let stopped = self.audio.stop();
                self.feedback_ended();
                match stopped {
                    Ok(pcm) => self.dispatch_audio(pcm),
                    Err(e) => self.core.on_capture_stop_failed(&e),
                }
            }
            Command::Ignore => {}
        }
    }

    fn dispatch_audio(&mut self, pcm: Vec<u8>) {
        let pcm = if self.settings.agc { hlz_text::auto_gain_s16le(&pcm) } else { pcm };
        let AudioOutcome::Transcribe { epoch, pcm } = self.core.on_audio_ready(pcm) else {
            return;
        };
        if self.core.is_translate_round() {
            self.dispatch_translate(epoch, pcm);
            return;
        }
        let cancel = CancelToken::new();
        let done = Arc::new(AtomicBool::new(false));
        // 看门狗：到总截止时间仍未完成则取消（transcribe_cancel 会尽快返回）。
        let wd_cancel = cancel.clone();
        let wd_done = Arc::clone(&done);
        let deadline = self.deadline;
        let _ = std::thread::Builder::new().name("hlz-deadline".to_string()).spawn(move || {
            let end = Instant::now() + deadline;
            while !wd_done.load(Ordering::SeqCst) && !wd_cancel.is_cancelled() {
                let now = Instant::now();
                if now >= end {
                    wd_cancel.cancel();
                    return;
                }
                std::thread::sleep((end - now).min(Duration::from_millis(100)));
            }
        });
        let tx = self.event_tx.clone();
        let transcriber = Arc::clone(&self.transcriber);
        let hotwords = self.hotwords.clone();
        let cancel_w = cancel.clone();
        let worker_done = Arc::clone(&done);
        let spawned = std::thread::Builder::new().name("hlz-transcribe".to_string()).spawn(move || {
            let result = match transcriber.transcribe_cancel(pcm, &cancel_w) {
                Ok(raw) => Ok(postprocess_transcript(&raw, &hotwords)),
                Err(e) => Err(if cancel_w.is_cancelled() { "转写超时或已取消".to_string() } else { e.to_string() }),
            };
            worker_done.store(true, Ordering::SeqCst);
            let _ = tx.send(Event::Transcribed { epoch, result });
        });
        match spawned {
            Ok(_) => self.cancel = Some(cancel),
            Err(e) => {
                done.store(true, Ordering::SeqCst);
                cancel.cancel();
                let _ = self.core.on_transcribe(epoch, Err(format!("创建转写线程失败: {e}")));
            }
        }
    }

    fn on_transcribed(&mut self, epoch: u64, result: Result<String, String>) {
        let accepted = self.core.on_transcribe(epoch, result);
        if self.core.phase() == Phase::Idle {
            self.cancel = None;
        }
        let Some((_epoch, text)) = accepted else {
            return;
        };
        // 识别成功即入库（与投递状态分离）；同一 session_id 幂等，重启不补发。
        if let Some(session) = self.core.session().cloned() {
            if self.history.is_some() {
                let entry = HistoryEntry::new_now(&text, &self.settings.mode, session.recorded_ms);
                self.submit_history(HistoryJob::Insert { session_id: session.session_id, entry });
            }
        }
        self.start_next_delivery();
    }

    /// 翻译轮次：先把录音交给本机引擎转写成原文，再调翻译接口，成功输出译文、失败退回原文。
    fn dispatch_translate(&mut self, epoch: u64, pcm: Vec<u8>) {
        let tx = self.event_tx.clone();
        let transcriber = Arc::clone(&self.transcriber);
        let hotwords = self.hotwords.clone();
        let translate = self.settings.translate.clone();
        let spawned = std::thread::Builder::new().name("hlz-translate".to_string()).spawn(move || {
            let original = match transcriber.transcribe_cancel(pcm, &CancelToken::new()) {
                Ok(raw) => postprocess_transcript(&raw, &hotwords),
                Err(e) => {
                    let _ = tx.send(Event::Translated { epoch, result: Err(format!("原文识别失败: {e}")), original: String::new() });
                    return;
                }
            };
            if original.trim().is_empty() {
                let _ = tx.send(Event::Translated { epoch, result: Err("没有识别到可翻译的内容".to_string()), original });
                return;
            }
            let result = crate::translate::translate_text(&translate, &original);
            let _ = tx.send(Event::Translated { epoch, result, original });
        });
        if let Err(e) = spawned {
            self.core.on_transcribe(epoch, Err(format!("创建翻译线程失败: {e}")));
        }
    }

    /// 翻译线程回报：译文成功则投递译文；翻译失败退回原文照常输出；原文识别失败按错误处理。
    fn on_translated(&mut self, epoch: u64, result: Result<String, String>, original: &str) {
        let original = original.trim();
        let (outcome, fallback_note) = match result {
            Ok(text) => (Ok(text), None),
            Err(e) if !original.is_empty() => (Ok(original.to_string()), Some(e)),
            Err(e) => (Err(format!("翻译失败: {e}")), None),
        };
        if let Some(note) = fallback_note {
            eprintln!("[hlz] 翻译失败，已输出原文: {note}");
            self.last_translate_error = Some(note);
        } else {
            self.last_translate_error = None;
        }
        let accepted = self.core.on_transcribe(epoch, outcome);
        if self.core.phase() == Phase::Idle {
            self.cancel = None;
        }
        let Some((_epoch, _text)) = accepted else {
            return;
        };
        self.start_next_delivery();
    }

    /// 最近一次翻译失败的说明（成功或未发生时为空）；运行时负责展示给用户。
    pub fn take_translate_error(&mut self) -> Option<String> {
        self.last_translate_error.take()
    }

    fn start_next_delivery(&mut self) {
        let Some(job) = self.core.begin_delivery() else {
            return;
        };
        let out = OutputJob { epoch: job.epoch, text: job.text, mode: self.settings.inject.clone(), target: job.target };
        if self.deliver_tx.send(out).is_err() {
            // 输出线程已不存在：没有任何外部输出发生，按明确失败处理。
            self.on_delivered(job.epoch, DeliveryStatus::Failed);
        }
    }

    fn on_delivered(&mut self, epoch: u64, status: DeliveryStatus) {
        let Some((session_id, status)) = self.core.on_delivery(epoch, status) else {
            return;
        };
        if self.history.is_some() {
            self.submit_history(HistoryJob::State { session_id, state: status.db_state() });
        }
    }

    /// 把写库任务交给历史线程；线程不可用时退回同步写库，保证记录不丢。
    fn submit_history(&self, job: HistoryJob) {
        let failed = match &self.history_tx {
            Some(tx) => match tx.send(job) {
                Ok(()) => return,
                Err(e) => e.0,
            },
            None => job,
        };
        self.write_history_now(failed);
    }

    fn write_history_now(&self, job: HistoryJob) {
        let Some(db) = &self.history else {
            return;
        };
        match job {
            HistoryJob::Insert { session_id, entry } => {
                if let Err(e) = db.insert_for_session(&session_id, &entry) {
                    eprintln!("[hlz] 历史入库失败: {e}");
                }
            }
            HistoryJob::State { session_id, state } => {
                if let Err(e) = db.set_session_state(&session_id, state) {
                    eprintln!("[hlz] 历史投递状态更新失败: {e}");
                }
            }
            HistoryJob::Barrier(ack) => {
                let _ = ack.send(());
            }
        }
    }

    /// 等此前提交的历史写入全部落库（测试与退出前用）；历史未启用时立即返回 true。
    pub fn flush_history(&self) -> bool {
        let Some(tx) = &self.history_tx else {
            return true;
        };
        let (ack_tx, ack_rx) = mpsc::channel();
        if tx.send(HistoryJob::Barrier(ack_tx)).is_err() {
            return false;
        }
        ack_rx.recv_timeout(Duration::from_secs(5)).is_ok()
    }

    /// Esc / 退出：作废未提交轮次并取消进行中的转写；已进入投递的轮次不动（文字已经或正在送出）。
    pub fn cancel(&mut self, reason: &str) -> bool {
        if !self.core.is_cancellable() {
            return false;
        }
        if let Some(token) = &self.cancel {
            token.cancel();
        }
        self.cancel = None;
        let phase = self.core.phase();
        if matches!(phase, Phase::Recording | Phase::Finalizing) {
            // 丢弃设备与已采集数据；返回的 PCM 不进转写。
            let _ = self.audio.stop();
            self.feedback_ended();
        }
        self.core.invalidate(reason)
    }

    /// 仅供测试缩短截止时间。
    #[cfg(test)]
    fn set_deadline(&mut self, d: Duration) {
        self.deadline = d;
    }
}

fn timestamp_nanos() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

impl Drop for Coordinator {
    fn drop(&mut self) {
        // 先还原系统静音等副作用，再收尾。
        self.feedback_ended();
        // 关闭历史队列，等它写完已提交的记录后再返回。
        self.history_tx.take();
        if let Some(join) = self.history_join.take() {
            let _ = join.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn tone_pcm(ms: usize) -> Vec<u8> {
        let frames = 16_000 * ms / 1000;
        let mut out = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let t = i as f32 / 16_000.0;
            let v = (t * 2.0 * std::f32::consts::PI * 440.0).sin() * 9000.0;
            out.extend_from_slice(&(v as i16).to_le_bytes());
        }
        out
    }

    struct FakeAudio {
        pcm: Vec<u8>,
        started: usize,
        stopped: usize,
    }
    impl AudioCapture for FakeAudio {
        fn start(&mut self) -> Result<(), String> {
            self.started += 1;
            Ok(())
        }
        fn stop(&mut self) -> Result<Vec<u8>, String> {
            self.stopped += 1;
            Ok(self.pcm.clone())
        }
    }

    struct FixedTranscriber(&'static str);
    impl Transcriber for FixedTranscriber {
        fn transcribe(&self, _pcm: Vec<u8>) -> Result<String, String> {
            Ok(self.0.to_string())
        }
    }

    #[derive(Default)]
    struct RecordingSink {
        calls: Mutex<Vec<(String, String, Option<isize>)>>,
        fail: Option<String>,
    }
    impl OutputSink for RecordingSink {
        fn deliver(&self, mode: &str, text: &str, target: Option<isize>) -> Result<(), String> {
            self.calls.lock().unwrap().push((mode.to_string(), text.to_string(), target));
            match &self.fail {
                Some(e) => Err(e.clone()),
                None => Ok(()),
            }
        }
    }

    fn settings() -> Settings {
        Settings { hotkey_mode: "toggle".into(), inject: "print".into(), ..Settings::default() }
    }

    fn tmp_db(name: &str) -> (Arc<HistoryDb>, std::path::PathBuf) {
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // legacy layout: <task>/src/crates/hlz-core -> <task>/tmp ; fresh checkout: <repo>/crates/hlz-core -> <repo>/tmp
        let task_root = match crate_dir.parent().and_then(|p| p.parent()).and_then(|p| p.file_name()) {
            Some(name) if name == "src" => crate_dir.join("../../.."),
            _ => crate_dir.join("../.."),
        };
        let dir = task_root.join("tmp/cargo-test")
            .join(format!("coordinator-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = HistoryDb::open(&dir.join("history.db")).unwrap();
        (Arc::new(db), dir)
    }

    fn target_ok() -> Option<isize> {
        Some(42)
    }

    fn pump_until_idle(coord: &mut Coordinator, max: Duration) {
        let start = Instant::now();
        while coord.phase() != Phase::Idle {
            if start.elapsed() > max {
                panic!("协调器超时未回到 Idle，当前 {:?}", coord.phase());
            }
            match coord.recv_timeout(Duration::from_millis(50)) {
                Ok(ev) => coord.handle(ev),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => panic!("事件通道断开"),
            }
        }
    }

    #[test]
    fn full_toggle_roundtrip_delivers_once_with_bound_target() {
        let (db, dir) = tmp_db("roundtrip");
        let sink = Arc::new(RecordingSink::default());
        let audio = FakeAudio { pcm: tone_pcm(400), started: 0, stopped: 0 };
        let mut coord = Coordinator::new(
            settings(),
            vec!["话痨熊".into()],
            Box::new(audio),
            Arc::new(FixedTranscriber("你好，话痨熊")),
            sink.clone(),
            Some(Arc::clone(&db)),
            target_ok,
        );
        coord.handle(Event::Trigger(TriggerEdge::Down));
        assert_eq!(coord.phase(), Phase::Recording);
        let sid = coord.current_session_id().unwrap().to_string();
        coord.handle(Event::Trigger(TriggerEdge::Down)); // toggle 停止
        pump_until_idle(&mut coord, Duration::from_secs(10));
        assert_eq!(coord.phase(), Phase::Idle);
        assert!(coord.take_last_error().is_none(), "成功路径不应留下错误");
        assert_eq!(coord.take_outcome(), Some(Outcome::Done));
        assert!(coord.flush_history(), "历史线程应处理完已提交的写入");
        let calls = sink.calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 1, "必须只投递一次");
        assert_eq!(calls[0].0, "print");
        assert_eq!(calls[0].1, "你好，话痨熊");
        assert_eq!(calls[0].2, Some(42), "必须绑定触发瞬间的前台窗口");
        let rows = db.recent(10).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].text, "你好，话痨熊");
        // 同一 session_id 重放（例如进程重启后的清理流程）不会再写一条。
        let again = db.insert_for_session(&sid, &HistoryEntry::new_now("重复", "offline", 1)).unwrap();
        assert!(again.is_none());
        assert_eq!(db.recent(10).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn poll_capture_auto_finishes_when_capture_reports_limit() {
        struct AutoEndAudio {
            pcm: Vec<u8>,
            stopped: Arc<std::sync::atomic::AtomicUsize>,
        }
        impl AudioCapture for AutoEndAudio {
            fn start(&mut self) -> Result<(), String> {
                Ok(())
            }
            fn stop(&mut self) -> Result<Vec<u8>, String> {
                self.stopped.fetch_add(1, Ordering::SeqCst);
                Ok(self.pcm.clone())
            }
            fn capture_ended(&self) -> Option<&'static str> {
                Some("limit")
            }
        }
        let stopped = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let sink = Arc::new(RecordingSink::default());
        let mut coord = Coordinator::new(
            settings(),
            Vec::new(),
            Box::new(AutoEndAudio { pcm: tone_pcm(400), stopped: Arc::clone(&stopped) }),
            Arc::new(FixedTranscriber("到限前的文字")),
            sink.clone(),
            None,
            target_ok,
        );
        coord.handle(Event::Trigger(TriggerEdge::Down));
        assert_eq!(coord.phase(), Phase::Recording);
        // 没有热键停止：主循环轮询发现采集端已到限，自动收尾、转写并投递。
        coord.poll_capture();
        assert_eq!(coord.phase(), Phase::Transcribing);
        coord.poll_capture(); // 重复轮询不得再次停止
        pump_until_idle(&mut coord, Duration::from_secs(10));
        assert_eq!(stopped.load(Ordering::SeqCst), 1, "采集端只应被停止一次");
        let calls = sink.calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, "到限前的文字");
        assert_eq!(coord.take_outcome(), Some(Outcome::Done));
        assert!(coord.take_last_error().is_none());
    }

    #[test]
    fn core_ignores_triggers_while_busy_and_drops_stale_epoch() {
        let mut c = Core::new("toggle", "t");
        assert_eq!(c.on_trigger(TriggerEdge::Down, Some(7)), Command::StartRecording);
        assert_eq!(c.phase(), Phase::Recording);
        assert_eq!(c.on_trigger(TriggerEdge::Up, None), Command::Ignore, "toggle 模式松开不触发");
        assert_eq!(c.on_trigger(TriggerEdge::Down, Some(7)), Command::StopRecording);
        assert_eq!(c.phase(), Phase::Finalizing);
        assert_eq!(c.on_trigger(TriggerEdge::Down, Some(7)), Command::Ignore, "收尾中忙");
        let epoch1 = c.epoch();
        assert_eq!(c.on_audio_ready(tone_pcm(400)), AudioOutcome::Transcribe { epoch: epoch1, pcm: tone_pcm(400) });
        assert_eq!(c.on_trigger(TriggerEdge::Down, Some(7)), Command::Ignore, "转写中忙，不排队");
        assert!(c.is_cancellable());
        assert!(c.invalidate("已取消"));
        assert_eq!(c.phase(), Phase::Idle);
        assert_eq!(c.on_transcribe(epoch1, Ok("迟到文本".into())), None, "作废轮次的结果必须丢弃");
        assert_eq!(c.phase(), Phase::Idle);
        assert_eq!(c.take_last_error().as_deref(), Some("已取消"));
        // 作废后新一轮 epoch 严格增大
        assert_eq!(c.on_trigger(TriggerEdge::Down, None), Command::StartRecording);
        assert!(c.epoch() > epoch1);
        let _ = epoch1;
    }

    #[test]
    fn core_hold_mode_stops_on_release_and_rejects_silence() {
        let mut c = Core::new("hold", "t");
        assert_eq!(c.on_trigger(TriggerEdge::Down, None), Command::StartRecording);
        // hold 模式：录音中再次收到 Down（长按自动重复）不得提前停止，仍保持录音。
        let epoch1 = c.epoch();
        assert_eq!(c.on_trigger(TriggerEdge::Down, None), Command::Ignore);
        assert_eq!(c.phase(), Phase::Recording);
        assert_eq!(c.on_trigger(TriggerEdge::Up, None), Command::StopRecording);
        assert_eq!(c.phase(), Phase::Finalizing);
        // 已进入收尾/转写后，Up 或再次 Down 都忽略。
        let AudioOutcome::Transcribe { epoch, .. } = c.on_audio_ready(tone_pcm(300)) else { panic!("应进入转写") };
        assert_eq!(epoch, epoch1);
        assert_eq!(c.on_trigger(TriggerEdge::Up, None), Command::Ignore);
        assert_eq!(c.on_trigger(TriggerEdge::Down, None), Command::Ignore);
        assert_eq!(c.phase(), Phase::Transcribing);
        assert_eq!(c.on_transcribe(epoch, Ok("   ".into())), None);
        assert_eq!(c.phase(), Phase::Idle);
        assert_eq!(c.take_outcome(), Some(Outcome::Empty));
        // 松开（Up）停止：hold 模式下 Up 才是常规停止方式
        assert_eq!(c.on_trigger(TriggerEdge::Down, None), Command::StartRecording);
        assert_eq!(c.on_trigger(TriggerEdge::Up, None), Command::StopRecording);
        // 静音被拒：不进入转写
        assert_eq!(c.on_audio_ready(vec![0u8; 32_000]), AudioOutcome::Rejected);
        assert_eq!(c.phase(), Phase::Idle);
        assert!(c.take_last_error().is_some());
    }

    #[test]
    fn core_delivery_only_once_and_cancel_refused_after_commit() {
        let mut c = Core::new("toggle", "t");
        c.on_trigger(TriggerEdge::Down, None);
        c.on_trigger(TriggerEdge::Down, None);
        let AudioOutcome::Transcribe { epoch, .. } = c.on_audio_ready(tone_pcm(400)) else { panic!() };
        assert!(c.on_transcribe(epoch, Ok("确定文本".into())).is_some());
        assert_eq!(c.phase(), Phase::Ready);
        assert!(!c.is_cancellable(), "Ready 之后已提交，Esc 不撤回");
        let job = c.begin_delivery().expect("应产出投递任务");
        assert_eq!(job.text, "确定文本");
        assert!(c.begin_delivery().is_none(), "同一轮不能投递两次");
        assert_eq!(c.phase(), Phase::Delivering);
        assert_eq!(c.on_delivery(epoch, DeliveryStatus::Dispatched), Some((job.session_id, DeliveryStatus::Dispatched)));
        assert_eq!(c.phase(), Phase::Idle);
        assert_eq!(c.take_outcome(), Some(Outcome::Done));
        assert_eq!(c.on_delivery(epoch, DeliveryStatus::Dispatched), None, "重复回报忽略");
    }

    #[test]
    fn delivery_status_mapping_distinguishes_pre_output_failure() {
        assert_eq!(DeliveryStatus::from_result(&Ok(())), DeliveryStatus::Dispatched);
        assert_eq!(DeliveryStatus::from_result(&Err("未知注入方式: foo".into())), DeliveryStatus::Failed);
        assert_eq!(DeliveryStatus::from_result(&Err("目标窗口未知，已停止自动输出".into())), DeliveryStatus::Failed);
        // 平台层可能在失败前已经送出部分文字（或回退二次派发），只能是未知。
        assert_eq!(
            DeliveryStatus::from_result(&Err("SendInput 注入失败或目标窗口已切换 (Win32 error 5)".into())),
            DeliveryStatus::Unknown
        );
        assert_eq!(DeliveryStatus::Unknown.db_state(), "unknown");
        assert_eq!(DeliveryStatus::Dispatched.db_state(), "dispatched");
    }

    #[test]
    fn delivery_failure_is_reported_unknown_and_never_retried() {
        let sink = Arc::new(RecordingSink { calls: Mutex::new(Vec::new()), fail: Some("剪贴板粘贴失败回退已触发".into()) });
        let audio = FakeAudio { pcm: tone_pcm(400), started: 0, stopped: 0 };
        let mut coord = Coordinator::new(
            settings(),
            Vec::new(),
            Box::new(audio),
            Arc::new(FixedTranscriber("文本")),
            sink.clone(),
            None,
            target_ok,
        );
        coord.handle(Event::Trigger(TriggerEdge::Down));
        coord.handle(Event::Trigger(TriggerEdge::Down));
        pump_until_idle(&mut coord, Duration::from_secs(10));
        // 输出线程回报后再等待一小段时间，确认没有后台自动重试。
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(sink.calls.lock().unwrap().len(), 1, "失败后不得自动重试");
        assert_eq!(coord.phase(), Phase::Idle);
        let err = coord.take_last_error().unwrap();
        assert!(err.contains("不会自动重试"), "err={err}");
    }

    #[test]
    fn slow_transcribe_is_cancelled_at_deadline_and_reported() {
        struct Never;
        impl Transcriber for Never {
            fn transcribe(&self, _pcm: Vec<u8>) -> Result<String, String> {
                Ok("不应出现".into())
            }
            fn transcribe_cancel(&self, _pcm: Vec<u8>, cancel: &CancelToken) -> Result<String, String> {
                while !cancel.is_cancelled() {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err("cancelled".into())
            }
        }
        let audio = FakeAudio { pcm: tone_pcm(400), started: 0, stopped: 0 };
        let sink = Arc::new(RecordingSink::default());
        let mut coord = Coordinator::new(
            settings(),
            Vec::new(),
            Box::new(audio),
            Arc::new(Never),
            sink.clone(),
            None,
            target_ok,
        );
        coord.set_deadline(Duration::from_millis(200));
        coord.handle(Event::Trigger(TriggerEdge::Down));
        coord.handle(Event::Trigger(TriggerEdge::Down));
        assert_eq!(coord.phase(), Phase::Transcribing);
        pump_until_idle(&mut coord, Duration::from_secs(5));
        let err = coord.take_last_error().unwrap();
        assert!(err.contains("超时") || err.contains("取消"), "err={err}");
        assert!(sink.calls.lock().unwrap().is_empty(), "超时轮次不得投递");
        assert_eq!(coord.take_outcome(), None);
    }

    #[test]
    fn cancel_during_recording_discards_audio_without_transcribing() {
        let audio = FakeAudio { pcm: tone_pcm(400), started: 0, stopped: 0 };
        let sink = Arc::new(RecordingSink::default());
        let mut coord = Coordinator::new(
            settings(),
            Vec::new(),
            Box::new(audio),
            Arc::new(FixedTranscriber("文本")),
            sink.clone(),
            None,
            target_ok,
        );
        coord.handle(Event::Trigger(TriggerEdge::Down));
        assert_eq!(coord.phase(), Phase::Recording);
        assert!(coord.cancel("Esc 取消"));
        assert_eq!(coord.phase(), Phase::Idle);
        assert!(coord.take_last_error().as_deref() == Some("Esc 取消"));
        std::thread::sleep(Duration::from_millis(100));
        assert!(sink.calls.lock().unwrap().is_empty());
        // 空闲时 cancel 是 no-op
        assert!(!coord.cancel("Esc 取消"));
    }
}
