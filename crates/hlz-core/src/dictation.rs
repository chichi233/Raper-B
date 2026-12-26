//! 听写状态机与服务：单飞（同时只允许一次录音或转写），超时/完成按 epoch 对齐。
//! 平台能力通过 [`AudioCapture`]、[`Transcriber`]、[`Injector`] 三个 trait 注入，便于离线单测。

use crate::postprocess_transcript;
use hlz_engine::{EngineClient, TranscribeRequest};
use hlz_platform::TriggerEdge;
use hlz_storage::{HistoryDb, HistoryEntry};
use hlz_text::classify_audio;
use hlz_types::Settings;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Instant;

/// 采集端：`start` 开始录音，`stop` 返回 16 kHz 单声道 s16le PCM。
pub trait AudioCapture {
    fn start(&mut self) -> Result<(), String>;
    fn stop(&mut self) -> Result<Vec<u8>, String>;

    /// 录音中的实时响度（0..1）；不提供的实现返回 0。
    fn peak_level(&self) -> f32 {
        0.0
    }

    /// 录音中的五段频段能量与绝对响度；不提供或尚未就绪时返回 None。
    fn band_levels(&mut self) -> Option<([f32; 5], f32)> {
        None
    }

    /// 采集线程是否已自行停下（到达时长上限或录音流出错），返回原因代码；未结束或不支持时返回 None。
    fn capture_ended(&self) -> Option<&'static str> {
        None
    }
}

/// 转写端：接收 16 kHz s16le PCM，返回引擎原始文本。
pub trait Transcriber: Send + Sync {
    fn transcribe(&self, pcm16k: Vec<u8>) -> Result<String, String>;

    /// 可取消转写：工作线程在请求进行中定期检查 `cancel`。默认实现退化为不可取消版本。
    fn transcribe_cancel(&self, pcm16k: Vec<u8>, _cancel: &hlz_engine::CancelToken) -> Result<String, String> {
        self.transcribe(pcm16k)
    }
}

/// 文本输出端：`mode` 为 `type` / `clipboard` / `print`。
pub trait Injector: Send + Sync {
    fn inject(&self, mode: &str, text: &str) -> Result<(), String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Recording,
    Transcribing,
}

/// 最近一轮听写的产出类别（驱动录音胶囊的「完成 / 内容为空」提示）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// 转写并注入成功。
    Done,
    /// 转写成功但清理后没有可注入的文字。
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    StartRecording,
    StopRecording,
    Ignore,
}

/// 听写状态机。toggle：按一次开始、再按一次停止并转写；hold：按下开始、松开停止。
/// `Transcribing` 期间所有触发都忽略（单飞），直到对应 epoch 的 `finish` 到达。
#[derive(Debug)]
pub struct DictationMachine {
    phase: Phase,
    epoch: u64,
    hold: bool,
}

impl DictationMachine {
    #[must_use]
    pub fn new(hotkey_mode: &str) -> Self {
        Self { phase: Phase::Idle, epoch: 0, hold: hotkey_mode.eq_ignore_ascii_case("hold") }
    }

    #[must_use]
    pub fn phase(&self) -> Phase {
        self.phase
    }

    #[must_use]
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// 收到热键边沿，返回录音端应执行的动作。
    pub fn on_trigger(&mut self, edge: TriggerEdge) -> Command {
        match (edge, self.phase) {
            (TriggerEdge::Down, Phase::Idle) => {
                self.epoch += 1;
                self.phase = Phase::Recording;
                Command::StartRecording
            }
            (TriggerEdge::Down, Phase::Recording) => {
                self.phase = Phase::Transcribing;
                Command::StopRecording
            }
            (TriggerEdge::Up, Phase::Recording) if self.hold => {
                self.phase = Phase::Transcribing;
                Command::StopRecording
            }
            _ => Command::Ignore,
        }
    }

    /// 录音启动失败、停止失败或音频被拒时回到空闲。
    pub fn reset(&mut self) {
        self.phase = Phase::Idle;
    }

    /// 转写任务完成；仅当 epoch 与当前一致且处于转写阶段才回到空闲。
    pub fn finish(&mut self, epoch: u64) -> bool {
        if self.phase == Phase::Transcribing && epoch == self.epoch {
            self.phase = Phase::Idle;
            true
        } else {
            false
        }
    }
}

#[derive(Debug)]
pub enum Event {
    Trigger(TriggerEdge),
    Finished { epoch: u64, result: Result<String, String> },
}

/// 听写服务：接收事件，驱动录音、转写线程、历史入库与文本注入。
pub struct DictationService {
    machine: DictationMachine,
    tx: Sender<Event>,
    transcriber: Arc<dyn Transcriber>,
    injector: Arc<dyn Injector>,
    history: Option<Arc<HistoryDb>>,
    settings: Settings,
    hotwords: Vec<String>,
    recording_started: Option<Instant>,
    last_recording_ms: i64,
    last_error: Option<String>,
    last_outcome: Option<Outcome>,
}

impl DictationService {
    pub fn new(
        hotkey_mode: &str,
        tx: Sender<Event>,
        transcriber: Arc<dyn Transcriber>,
        injector: Arc<dyn Injector>,
        history: Option<Arc<HistoryDb>>,
        settings: Settings,
        hotwords: Vec<String>,
    ) -> Self {
        Self {
            machine: DictationMachine::new(hotkey_mode),
            tx,
            transcriber,
            injector,
            history,
            settings,
            hotwords,
            recording_started: None,
            last_recording_ms: 0,
            last_error: None,
            last_outcome: None,
        }
    }

    #[must_use]
    pub fn phase(&self) -> Phase {
        self.machine.phase()
    }

    #[must_use]
    pub fn epoch(&self) -> u64 {
        self.machine.epoch()
    }

    /// 取走最近一次失败原因（录音启动/停止、音频被拒、转写或注入失败）。
    pub fn take_last_error(&mut self) -> Option<String> {
        self.last_error.take()
    }

    /// 取走最近一轮的产出类别（完成 / 内容为空）。
    pub fn take_outcome(&mut self) -> Option<Outcome> {
        self.last_outcome.take()
    }

    /// 处理一个事件。`Finished` 只会由转写线程投递到同一通道。
    pub fn handle<A: AudioCapture + ?Sized>(&mut self, audio: &mut A, event: Event) {
        match event {
            Event::Trigger(edge) => match self.machine.on_trigger(edge) {
                Command::StartRecording => {
                    if let Err(err) = audio.start() {
                        self.machine.reset();
                        self.last_error = Some(format!("录音启动失败: {err}"));
                        eprintln!("[hlz] 录音启动失败: {err}");
                    } else {
                        self.recording_started = Some(Instant::now());
                    }
                }
                Command::StopRecording => {
                    let ms = self.recording_started.take().map_or(0, |t| t.elapsed().as_millis() as i64);
                    match audio.stop() {
                        Ok(pcm) => {
                            if let Some(code) = classify_audio(&pcm) {
                                self.machine.reset();
                                self.last_error = Some(code.to_string());
                                eprintln!("[hlz] 音频被拒绝: {code}");
                            } else {
                                self.last_recording_ms = ms;
                                let epoch = self.machine.epoch();
                                let tx = self.tx.clone();
                                let transcriber = Arc::clone(&self.transcriber);
                                let spawned = std::thread::Builder::new()
                                    .name("hlz-transcribe".to_string())
                                    .spawn(move || {
                                        let result = transcriber.transcribe(pcm);
                                        let _ = tx.send(Event::Finished { epoch, result });
                                    });
                                if let Err(err) = spawned {
                                    self.machine.reset();
                                    self.last_error = Some(format!("创建转写线程失败: {err}"));
                                    eprintln!("[hlz] 创建转写线程失败: {err}");
                                }
                            }
                        }
                        Err(err) => {
                            self.machine.reset();
                            self.last_error = Some(format!("录音停止失败: {err}"));
                            eprintln!("[hlz] 录音停止失败: {err}");
                        }
                    }
                }
                Command::Ignore => {}
            },
            Event::Finished { epoch, result } => {
                if !self.machine.finish(epoch) {
                    return; // 过期 epoch 或不在转写阶段，丢弃
                }
                let ms = self.last_recording_ms;
                match result {
                    Ok(raw) => {
                        let text = postprocess_transcript(&raw, &self.hotwords);
                        if text.trim().is_empty() {
                            self.last_outcome = Some(Outcome::Empty);
                            return;
                        }
                        if let Some(history) = &self.history {
                            let entry = HistoryEntry::new_now(&text, &self.settings.mode, ms);
                            if let Err(err) = history.insert(&entry) {
                                eprintln!("[hlz] 历史入库失败: {err}");
                            }
                        }
                        if let Err(err) = self.injector.inject(&self.settings.inject, &text) {
                            self.last_error = Some(format!("文本注入失败: {err}"));
                            eprintln!("[hlz] 文本注入失败: {err}");
                        } else {
                            self.last_outcome = Some(Outcome::Done);
                        }
                    }
                    Err(err) => {
                        self.last_error = Some(format!("转写失败: {err}"));
                        eprintln!("[hlz] 转写失败: {err}");
                    }
                }
            }
        }
    }
}

/// 构造发送给引擎的提示词：固定中文前缀 + 热词表（最多 40 个）。
#[must_use]
pub fn build_prompt(hotwords: &[String]) -> String {
    let words: Vec<&str> = hotwords.iter().map(String::as_str).filter(|w| !w.is_empty()).take(40).collect();
    if words.is_empty() {
        "语音输入法".to_string()
    } else {
        format!("语音输入法，热词：{}", words.join("、"))
    }
}

/// 真实引擎转写器：按设置选择模型，把 16 kHz PCM 包成 WAV 后走本地 HTTP 转写。
pub struct EngineTranscriber {
    client: EngineClient,
    model: String,
    language: String,
    prompt: String,
}

impl EngineTranscriber {
    /// 仅支持离线整包转写：`mode=stream` 需要显式 `stream=true` 与合法终帧，当前引擎调用层
    /// 未开放该入口，遇到旧配置直接报错提示切回 offline，避免把半句识别结果发出。
    pub fn from_settings(settings: &Settings, port: u16, hotwords: &[String]) -> Result<Self, String> {
        if settings.mode.eq_ignore_ascii_case("stream") {
            return Err("当前版本仅支持离线整包转写（mode=offline）；请把配置里的 mode 与 model 同步改为离线后再试".to_string());
        }
        let client = EngineClient::from_port(port).map_err(|e| e.to_string())?;
        Ok(Self {
            client,
            model: settings.model.clone(),
            language: settings.language.clone(),
            prompt: build_prompt(hotwords),
        })
    }
}

impl Transcriber for EngineTranscriber {
    fn transcribe(&self, pcm16k: Vec<u8>) -> Result<String, String> {
        self.transcribe_cancel(pcm16k, &hlz_engine::CancelToken::new())
    }

    fn transcribe_cancel(&self, pcm16k: Vec<u8>, cancel: &hlz_engine::CancelToken) -> Result<String, String> {
        // 原声判定通过后、封包前追加 0.3 秒尾静音（对齐旧版 add_tail_silence）。
        let pcm = hlz_text::append_tail_silence(&pcm16k, hlz_text::TAIL_SILENCE_S);
        let wav = hlz_engine::wrap_wav_pcm16(&pcm);
        let req = TranscribeRequest {
            wav,
            model: self.model.clone(),
            language: self.language.clone(),
            prompt: self.prompt.clone(),
        };
        self.client.transcribe_with_cancel(&req, Some(cancel)).map(|r| r.text).map_err(|e| e.to_string())
    }
}

/// 真实文本输出：投递到当前前台窗口。
pub struct SystemInjector;

impl Injector for SystemInjector {
    fn inject(&self, mode: &str, text: &str) -> Result<(), String> {
        hlz_platform::inject_text(mode, text)
    }
}

#[cfg(windows)]
pub struct SystemAudio {
    recorder: Option<hlz_platform::audio::AudioRecorder>,
}

#[cfg(windows)]
impl Default for SystemAudio {
    fn default() -> Self {
        Self { recorder: None }
    }
}

#[cfg(windows)]
impl AudioCapture for SystemAudio {
    fn start(&mut self) -> Result<(), String> {
        if self.recorder.is_some() {
            return Err("录音已在进行".to_string());
        }
        self.recorder = Some(hlz_platform::audio::AudioRecorder::start()?);
        Ok(())
    }

    fn stop(&mut self) -> Result<Vec<u8>, String> {
        let recorder = self.recorder.take().ok_or_else(|| "当前没有进行中的录音".to_string())?;
        let recorded = recorder.stop()?;
        if recorded.truncated {
            eprintln!("[hlz] 录音超过 110 秒，已截断到前 110 秒");
        }
        Ok(recorded.pcm_s16le)
    }

    fn peak_level(&self) -> f32 {
        self.current_level()
    }

    fn band_levels(&mut self) -> Option<([f32; 5], f32)> {
        self.poll_bands()
    }

    fn capture_ended(&self) -> Option<&'static str> {
        let recorder = self.recorder.as_ref()?;
        if recorder.callback_error().is_some() {
            return Some("error");
        }
        if recorder.limit_reached() || recorder.is_finished() {
            return Some("limit");
        }
        None
    }
}

#[cfg(windows)]
impl SystemAudio {
    /// 录音进行中的实时电平（RMS 0..1）；未在录音时返回 0。
    #[must_use]
    pub fn current_level(&self) -> f32 {
        self.recorder.as_ref().map_or(0.0, hlz_platform::audio::AudioRecorder::current_level)
    }

    /// 录音进行中的五段频段能量与绝对响度（每 50 ms 一块）；未在录音或尚未凑满一块返回 None。
    #[must_use]
    pub fn poll_bands(&self) -> Option<([f32; 5], f32)> {
        self.recorder.as_ref().and_then(hlz_platform::audio::AudioRecorder::poll_bands)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hlz_storage::HistoryDb;
    use hlz_types::Settings;
    use std::sync::mpsc::{channel, Receiver};
    use std::sync::Mutex;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn pcm_tone(ms: u32) -> Vec<u8> {
        let n = 16_000 * ms / 1000;
        let mut out = Vec::with_capacity(n as usize * 2);
        for i in 0..n {
            let t = i as f32 / 16_000.0;
            let v = (t * 440.0 * std::f32::consts::TAU).sin() * 6000.0;
            out.extend_from_slice(&(v as i16).to_le_bytes());
        }
        out
    }

    struct FakeAudio {
        pcm: Vec<u8>,
        running: bool,
        start_calls: usize,
    }

    impl FakeAudio {
        fn new(pcm: Vec<u8>) -> Self {
            Self { pcm, running: false, start_calls: 0 }
        }
    }

    impl AudioCapture for FakeAudio {
        fn start(&mut self) -> Result<(), String> {
            self.running = true;
            self.start_calls += 1;
            Ok(())
        }

        fn stop(&mut self) -> Result<Vec<u8>, String> {
            if !self.running {
                return Err("not recording".to_string());
            }
            self.running = false;
            Ok(self.pcm.clone())
        }
    }

    struct FakeTranscriber {
        text: String,
    }

    impl Transcriber for FakeTranscriber {
        fn transcribe(&self, pcm: Vec<u8>) -> Result<String, String> {
            if pcm.is_empty() {
                return Err("empty pcm".to_string());
            }
            std::thread::sleep(Duration::from_millis(30));
            Ok(self.text.clone())
        }
    }

    #[derive(Default)]
    struct FakeInjector {
        calls: Mutex<Vec<(String, String)>>,
    }

    impl Injector for FakeInjector {
        fn inject(&self, mode: &str, text: &str) -> Result<(), String> {
            self.calls.lock().unwrap().push((mode.to_string(), text.to_string()));
            Ok(())
        }
    }

    fn temp_db_path(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // legacy layout: <task>/src/crates/hlz-core -> <task>/tmp ; fresh checkout: <repo>/crates/hlz-core -> <repo>/tmp
        let task_root = match crate_dir.parent().and_then(|p| p.parent()).and_then(|p| p.file_name()) {
            Some(rel) if rel == "src" => crate_dir.join("../../.."),
            _ => crate_dir.join("../.."),
        };
        let dir = task_root.join(format!("tmp/cargo-test/dictation-{name}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("history.db")
    }

    #[test]
    fn machine_toggle_is_single_flight() {
        let mut m = DictationMachine::new("toggle");
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.on_trigger(TriggerEdge::Down), Command::StartRecording);
        assert_eq!(m.phase(), Phase::Recording);
        assert_eq!(m.epoch(), 1);
        // 转写期间再触发：忽略，不重复开始
        assert_eq!(m.on_trigger(TriggerEdge::Down), Command::StopRecording);
        assert_eq!(m.phase(), Phase::Transcribing);
        assert_eq!(m.on_trigger(TriggerEdge::Down), Command::Ignore);
        assert!(!m.finish(999), "stale epoch must not finish current transcription");
        assert_eq!(m.phase(), Phase::Transcribing);
        assert!(m.finish(1));
        assert_eq!(m.phase(), Phase::Idle);
        assert!(!m.finish(1), "duplicate finish is ignored");
        assert_eq!(m.on_trigger(TriggerEdge::Down), Command::StartRecording);
        assert_eq!(m.epoch(), 2);
    }

    #[test]
    fn machine_hold_stops_on_release() {
        let mut m = DictationMachine::new("hold");
        assert_eq!(m.on_trigger(TriggerEdge::Down), Command::StartRecording);
        assert_eq!(m.on_trigger(TriggerEdge::Down), Command::StopRecording);
        // 已进入转写，重复 Down / Up 都忽略
        assert_eq!(m.on_trigger(TriggerEdge::Down), Command::Ignore);
        assert_eq!(m.on_trigger(TriggerEdge::Up), Command::Ignore);
        assert!(m.finish(m.epoch()));
        assert_eq!(m.on_trigger(TriggerEdge::Down), Command::StartRecording);
        assert_eq!(m.phase(), Phase::Recording);
        assert_eq!(m.on_trigger(TriggerEdge::Up), Command::StopRecording);
        assert_eq!(m.phase(), Phase::Transcribing);
        // toggle 模式下 Up 永远忽略
        let mut t = DictationMachine::new("toggle");
        assert_eq!(t.on_trigger(TriggerEdge::Down), Command::StartRecording);
        assert_eq!(t.on_trigger(TriggerEdge::Up), Command::Ignore);
        assert_eq!(t.phase(), Phase::Recording);
    }

    #[test]
    fn reset_returns_to_idle() {
        let mut m = DictationMachine::new("toggle");
        m.on_trigger(TriggerEdge::Down);
        m.reset();
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.on_trigger(TriggerEdge::Down), Command::StartRecording);
    }

    #[test]
    fn service_records_postprocesses_injects_and_persists() {
        let db = Arc::new(HistoryDb::open(&temp_db_path("service")).unwrap());
        let injector = Arc::new(FakeInjector::default());
        let (tx, rx): (Sender<Event>, Receiver<Event>) = channel();
        let transcriber = Arc::new(FakeTranscriber { text: "用 audio cpp，用 audio cpp".to_string() });
        let hotwords = vec!["audio.cpp".to_string()];
        let settings = Settings::default();
        let mut service = DictationService::new(
            "toggle",
            tx.clone(),
            transcriber,
            injector.clone(),
            Some(Arc::clone(&db)),
            settings,
            hotwords,
        );
        let mut audio = FakeAudio::new(pcm_tone(500));

        service.handle(&mut audio, Event::Trigger(TriggerEdge::Down));
        assert_eq!(service.phase(), Phase::Recording);
        assert!(audio.running);
        service.handle(&mut audio, Event::Trigger(TriggerEdge::Down));
        assert_eq!(service.phase(), Phase::Transcribing);
        assert!(!audio.running);
        // 转写中再次触发：状态机忽略，不会重新开始录音
        service.handle(&mut audio, Event::Trigger(TriggerEdge::Down));
        assert!(!audio.running);

        let finished = rx.recv_timeout(Duration::from_secs(10)).expect("worker must send Finished");
        assert!(matches!(finished, Event::Finished { .. }));
        // 先送一个错误 epoch，不应推进状态或输出
        service.handle(&mut audio, Event::Finished { epoch: 999, result: Ok("stale".to_string()) });
        assert_eq!(service.phase(), Phase::Transcribing);
        assert!(injector.calls.lock().unwrap().is_empty());

        service.handle(&mut audio, finished);
        assert_eq!(service.phase(), Phase::Idle);
        let calls = injector.calls.lock().unwrap().clone();
        assert_eq!(calls, vec![("type".to_string(), "用 audio.cpp".to_string())]);
        assert_eq!(db.count().unwrap(), 1);
        let recent = db.recent(5).unwrap();
        assert_eq!(recent[0].text, "用 audio.cpp");
        assert_eq!(recent[0].mode, "offline");
    }

    #[test]
    fn service_rejects_silent_audio_and_recovers() {
        let injector = Arc::new(FakeInjector::default());
        let (tx, rx) = channel::<Event>();
        let mut service = DictationService::new(
            "toggle",
            tx,
            Arc::new(FakeTranscriber { text: "不会走到这里".to_string() }),
            injector.clone(),
            None,
            Settings::default(),
            Vec::new(),
        );
        let mut audio = FakeAudio::new(vec![0u8; 16_000 * 2]);
        service.handle(&mut audio, Event::Trigger(TriggerEdge::Down));
        service.handle(&mut audio, Event::Trigger(TriggerEdge::Down));
        assert_eq!(service.phase(), Phase::Idle);
        assert!(rx.try_recv().is_err(), "silent audio must not spawn transcription");
        assert!(injector.calls.lock().unwrap().is_empty());

        // 下一次触底可以重新开始录音
        let mut audio2 = FakeAudio::new(pcm_tone(500));
        service.handle(&mut audio2, Event::Trigger(TriggerEdge::Down));
        assert_eq!(service.phase(), Phase::Recording);
        assert_eq!(audio2.start_calls, 1);
    }

    #[test]
    fn starter_failure_returns_to_idle() {
        struct FailingAudio;
        impl AudioCapture for FailingAudio {
            fn start(&mut self) -> Result<(), String> {
                Err("no device".to_string())
            }
            fn stop(&mut self) -> Result<Vec<u8>, String> {
                Err("not recording".to_string())
            }
        }
        let (tx, _rx) = channel::<Event>();
        let mut service = DictationService::new(
            "toggle",
            tx,
            Arc::new(FakeTranscriber { text: String::new() }),
            Arc::new(FakeInjector::default()),
            None,
            Settings::default(),
            Vec::new(),
        );
        let mut audio = FailingAudio;
        service.handle(&mut audio, Event::Trigger(TriggerEdge::Down));
        assert_eq!(service.phase(), Phase::Idle);
    }

    #[test]
    fn build_prompt_uses_hotwords() {
        assert_eq!(build_prompt(&[]), "语音输入法");
        let words = vec!["audio.cpp".to_string(), "R2T2".to_string()];
        assert_eq!(build_prompt(&words), "语音输入法，热词：audio.cpp、R2T2");
    }
}
