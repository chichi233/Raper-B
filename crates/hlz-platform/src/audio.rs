//! WASAPI 录音（经 cpal）：按设备原生采样率采集，混为单声道后线性重采样到 16 kHz s16le。
//! 上层服务在停止时调用 [`AudioRecorder::stop`] 获取 PCM 字节。

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// 引擎要求的采样率。
pub const TARGET_RATE: u32 = 16_000;

/// 单次录音软上限（秒）。
pub const MAX_RECORD_SECONDS: u64 = 110;

#[derive(Debug, Clone)]
pub struct RecordedAudio {
    /// 16 kHz 单声道 16-bit 小端 PCM。
    pub pcm_s16le: Vec<u8>,
    /// 采集设备的原始采样率。
    pub device_rate: u32,
    /// 采集设备的原始声道数。
    pub device_channels: u16,
    /// 重采样后的采样点数（16 kHz 下的帧数）。
    pub frames: usize,
    /// 是否超过 110 秒并被截断。
    pub truncated: bool,
}

struct CaptureShared {
    samples: Mutex<Vec<f32>>,
    callback_error: Mutex<Option<String>>,
    stop: AtomicBool,
    limit: AtomicBool,
    finished: AtomicBool,
    max_frames: AtomicUsize,
}

/// 一次进行中的录音。采集流与看门狗在专用线程里运行；句柄可跨线程持有。
pub struct AudioRecorder {
    shared: Arc<CaptureShared>,
    join: Option<JoinHandle<Result<RecordedAudio, String>>>,
    bands: Mutex<BandsState>,
    device_rate: u32,
    device_channels: u16,
    started: Instant,
}

/// `poll_bands` 的游标状态：已消费到的样本位置 + 五段分析器。
struct BandsState {
    bands: Bands,
    pos: usize,
}

impl AudioRecorder {
    /// 打开默认输入设备并开始录音。失败时返回可读的中文/英文原因。
    pub fn start() -> Result<Self, String> {
        let shared = Arc::new(CaptureShared {
            samples: Mutex::new(Vec::new()),
            callback_error: Mutex::new(None),
            stop: AtomicBool::new(false),
            limit: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            max_frames: AtomicUsize::new(0),
        });
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(u32, u16), String>>();
        let thread_shared = Arc::clone(&shared);
        let join = std::thread::Builder::new()
            .name("hlz-audio-capture".to_string())
            .spawn(move || capture_thread(thread_shared, ready_tx))
            .map_err(|e| format!("创建录音线程失败: {e}"))?;
        match ready_rx.recv() {
            Ok(Ok((device_rate, device_channels))) => Ok(Self {
                shared,
                join: Some(join),
                bands: Mutex::new(BandsState { bands: Bands::new(device_rate), pos: 0 }),
                device_rate,
                device_channels,
                started: Instant::now(),
            }),
            Ok(Err(e)) => {
                let _ = join.join();
                Err(e)
            }
            Err(_) => {
                let _ = join.join();
                Err("录音线程在就绪前退出".to_string())
            }
        }
    }

    /// 从开始到现在的录音时长。
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// 实时音量电平：最近约 33 ms 的 RMS（0..1 量级，静音为 0）。
    /// 可在录音进行中从另一线程轮询，用于录音胶囊的波形。
    #[must_use]
    pub fn current_level(&self) -> f32 {
        let Ok(buf) = self.shared.samples.lock() else {
            return 0.0;
        };
        let window = (self.device_rate as usize / 30).max(256);
        let start = buf.len().saturating_sub(window);
        rms_f32(&buf[start..])
    }

    /// 实时五段频段能量与绝对响度（旧版 `Bands.poll` 的移植）：
    /// 每凑满一个 50 ms 块算一次；未满一块返回 None。
    /// 返回 `(五段能量 0..1（低→高）, loudness 0..1)`。
    pub fn poll_bands(&self) -> Option<([f32; BAND_COUNT], f32)> {
        let mut st = self.bands.lock().ok()?;
        let chunk = {
            let Ok(buf) = self.shared.samples.lock() else {
                return None;
            };
            let end = buf.len();
            if end <= st.pos {
                st.pos = end;
                return None;
            }
            let chunk = buf[st.pos..end].to_vec();
            st.pos = end;
            chunk
        };
        // 频段滤波在锁外执行，采集回调无需等待分析。
        st.bands.push(&chunk)
    }

    /// 采集回调中记录的最近一次错误（不阻断停止流程）。
    #[must_use]
    pub fn callback_error(&self) -> Option<String> {
        self.shared.callback_error.lock().ok().and_then(|e| e.clone())
    }

    /// 采集线程是否已因到限/错误自动结束（结果由 `stop` 取回）。
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.shared.finished.load(Ordering::SeqCst)
    }

    /// 是否触发过 110 秒硬上限。
    #[must_use]
    pub fn limit_reached(&self) -> bool {
        self.shared.limit.load(Ordering::SeqCst)
    }

    /// 停止录音并取回已在线程内完成的 PCM；只等待线程收尾，不做重采样。
    pub fn stop(mut self) -> Result<RecordedAudio, String> {
        self.shared.stop.store(true, Ordering::SeqCst);
        let joined = self.join.take().map_or_else(
            || Err("录音线程句柄缺失".to_string()),
            |handle| {
                handle
                    .join()
                    .map_err(|_| "录音线程异常退出".to_string())?
            },
        )?;
        let mut out = joined;
        out.device_rate = self.device_rate;
        out.device_channels = self.device_channels;
        Ok(out)
    }
}

impl Drop for AudioRecorder {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

fn capture_thread(
    shared: Arc<CaptureShared>,
    ready: mpsc::Sender<Result<(u32, u16), String>>,
) -> Result<RecordedAudio, String> {
    let setup = (|| -> Result<(cpal::Stream, u32, u16, usize), String> {
        let host = cpal::default_host();
        let device = host.default_input_device().ok_or_else(|| "未找到默认录音设备".to_string())?;
        let supported = device.default_input_config().map_err(|e| format!("读取默认录音格式失败: {e}"))?;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();
        let device_rate = config.sample_rate.0;
        let device_channels = config.channels;
        let max_frames = device_rate as usize * MAX_RECORD_SECONDS as usize;
        shared.max_frames.store(max_frames, Ordering::SeqCst);
        if let Ok(mut buf) = shared.samples.lock() {
            *buf = Vec::with_capacity(device_rate as usize * 8);
        }
        let stream = match sample_format {
            SampleFormat::F32 => build_input::<f32, _>(&device, &config, &shared, |v| v),
            SampleFormat::F64 => build_input::<f64, _>(&device, &config, &shared, |v| v as f32),
            SampleFormat::I16 => build_input::<i16, _>(&device, &config, &shared, |v| v as f32 / 32_768.0),
            SampleFormat::U16 => build_input::<u16, _>(&device, &config, &shared, |v| (v as f32 - 32_768.0) / 32_768.0),
            SampleFormat::I32 => build_input::<i32, _>(&device, &config, &shared, |v| v as f32 / 2_147_483_648.0),
            SampleFormat::U32 => build_input::<u32, _>(&device, &config, &shared, |v| (v as f32 - 2_147_483_648.0) / 2_147_483_648.0),
            SampleFormat::I64 => build_input::<i64, _>(&device, &config, &shared, |v| v as f32 / 9_223_372_036_854_775_808.0),
            SampleFormat::U64 => build_input::<u64, _>(&device, &config, &shared, |v| (v as f32 - 9_223_372_036_854_775_808.0) / 9_223_372_036_854_775_808.0),
            SampleFormat::I8 => build_input::<i8, _>(&device, &config, &shared, |v| v as f32 / 128.0),
            SampleFormat::U8 => build_input::<u8, _>(&device, &config, &shared, |v| (v as f32 - 128.0) / 128.0),
            other => Err(format!("不支持的输入采样格式: {other:?}")),
        }?;
        stream.play().map_err(|e| format!("启动录音流失败: {e}"))?;
        Ok((stream, device_rate, device_channels, max_frames))
    })();
    let (stream, device_rate, device_channels, max_frames) = match setup {
        Ok(v) => {
            let _ = ready.send(Ok((v.1, v.2)));
            v
        }
        Err(e) => {
            shared.finished.store(true, Ordering::SeqCst);
            let _ = ready.send(Err(e.clone()));
            return Err(e);
        }
    };
    let started = Instant::now();
    let deadline = Duration::from_secs(MAX_RECORD_SECONDS);
    while !shared.stop.load(Ordering::SeqCst) {
        if started.elapsed() >= deadline {
            shared.limit.store(true, Ordering::SeqCst);
            shared.stop.store(true, Ordering::SeqCst);
            break;
        }
        if shared.callback_error.lock().map_or(false, |e| e.is_some()) {
            shared.stop.store(true, Ordering::SeqCst);
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    drop(stream);
    std::thread::sleep(Duration::from_millis(40));
    let result = finalize(&shared, device_rate, device_channels, max_frames);
    shared.finished.store(true, Ordering::SeqCst);
    result
}

fn finalize(
    shared: &CaptureShared,
    device_rate: u32,
    device_channels: u16,
    max_frames: usize,
) -> Result<RecordedAudio, String> {
    if let Some(err) = shared.callback_error.lock().ok().and_then(|e| e.clone()) {
        return Err(format!("录音流错误: {err}"));
    }
    let collected = shared.samples.lock().map_err(|_| "录音缓冲区锁失效".to_string())?;
    let truncated = shared.limit.load(Ordering::SeqCst) || collected.len() >= max_frames;
    let mono = &collected[..collected.len().min(max_frames)];
    // 与旧版 MCI→`_resample_to_16k_mono` 路径一致：先量化为设备采样率的 s16le，
    // 再用受快照（legacy_parity.json）守护的整数混音/线性插值实现降到 16 kHz。
    let at_device_rate = f32_to_s16le(mono);
    drop(collected);
    let pcm_s16le = hlz_text::resample_s16le_to_16k(&at_device_rate, 1, device_rate)
        .map_err(|e| format!("重采样失败: {e}"))?;
    let frames = pcm_s16le.len() / 2;
    Ok(RecordedAudio { pcm_s16le, device_rate, device_channels, frames, truncated })
}

fn build_input<T, F>(
    device: &cpal::Device,
    config: &StreamConfig,
    shared: &Arc<CaptureShared>,
    convert: F,
) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample + Copy + Send + 'static,
    F: Fn(T) -> f32 + Send + 'static,
{
    let data_shared = Arc::clone(shared);
    let error_shared = Arc::clone(shared);
    let channels = config.channels.max(1) as usize;
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                if data_shared.stop.load(Ordering::SeqCst) {
                    return;
                }
                let max_frames = data_shared.max_frames.load(Ordering::SeqCst);
                let Ok(mut buf) = data_shared.samples.lock() else { return };
                for frame in data.chunks(channels) {
                    if buf.len() >= max_frames {
                        data_shared.limit.store(true, Ordering::SeqCst);
                        data_shared.stop.store(true, Ordering::SeqCst);
                        break;
                    }
                    let sum: f32 = frame.iter().map(|s| convert(*s)).sum();
                    buf.push(sum / frame.len() as f32);
                }
            },
            move |err| {
                if let Ok(mut slot) = error_shared.callback_error.lock() {
                    if slot.is_none() {
                        *slot = Some(err.to_string());
                    }
                }
                error_shared.stop.store(true, Ordering::SeqCst);
            },
            None,
        )
        .map_err(|e| format!("创建录音流失败: {e}"))
}

/// f32 [-1,1] 样本转 16-bit 小端 PCM（带饱和裁剪）。
#[must_use]
pub fn f32_to_s16le(samples: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 2);
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let v = (clamped * 32_767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// 一段 f32 样本的均方根（RMS）；空切片返回 0。
#[must_use]
pub fn rms_f32(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|&s| (s as f64) * (s as f64)).sum();
    (sum / samples.len() as f64).sqrt() as f32
}

/// 五段频谱分析的中心频率（Hz，低→高）。
pub const BAND_CENTERS: [f32; BAND_COUNT] = [125.0, 400.0, 1000.0, 2500.0, 6000.0];
/// 频段数量（与胶囊五根柱子一一对应）。
pub const BAND_COUNT: usize = 5;

/// 五段频谱能量分析（旧版 `Bands`）：5 个二阶带通 biquad 滤波，50 ms 一块。
/// 输出五段相对能量（0..1）与绝对响度（0..1），驱动胶囊白条起伏与静音判据。
pub struct Bands {
    fs: u32,
    block: usize,
    /// 每段系数 `(b0, b2, a1, a2)`；b1 恒为 0。
    coef: [(f64, f64, f64, f64); BAND_COUNT],
    /// 每段滤波器状态 `[x1, x2, y1, y2]`。
    state: [[f64; 4]; BAND_COUNT],
    /// 不足一块的尾巴样本。
    pending: Vec<f32>,
    /// 五段共用的参考峰值（不各自归一，段间才有强弱对比）。
    gref: f32,
    /// 每段自己的慢速平均（判断这一段此刻比平时响多少；约 0.4 s 时间常数）。
    avg: [f32; BAND_COUNT],
    /// 自适应底噪（原始 RMS 尺度）。
    noise: f32,
    loudness: f32,
}

impl Bands {
    /// `fs` 为输入采样率（Hz）；块长取 50 ms。滤波器按 125/400/1000/2500/6000 Hz 设计，Q=1.15。
    #[must_use]
    pub fn new(fs: u32) -> Self {
        let fs = fs.max(1000);
        let q = 1.15f64;
        let coef = std::array::from_fn(|i| {
            let w0 = 2.0 * std::f64::consts::PI * f64::from(BAND_CENTERS[i]) / f64::from(fs);
            let alpha = w0.sin() / (2.0 * q);
            let a0 = 1.0 + alpha;
            (alpha / a0, -alpha / a0, (-2.0 * w0.cos()) / a0, (1.0 - alpha) / a0)
        });
        Self {
            fs,
            block: (fs as usize / 20).max(1),
            coef,
            state: [[0.0; 4]; BAND_COUNT],
            pending: Vec::with_capacity((fs as usize / 10).max(1)),
            gref: 0.02,
            avg: [0.004; BAND_COUNT],
            noise: 0.0,
            loudness: 0.0,
        }
    }

    /// 输入采样率。
    #[must_use]
    pub fn rate(&self) -> u32 {
        self.fs
    }

    /// 每块样本数（50 ms）。
    #[must_use]
    pub fn block_samples(&self) -> usize {
        self.block
    }

    /// 最近一次算出的绝对响度（0..1）。
    #[must_use]
    pub fn loudness(&self) -> f32 {
        self.loudness
    }

    /// 喂入设备采样率下的单声道样本。凑满至少一个 50 ms 块时返回
    /// `Some((五段能量 0..1（低→高）, 绝对响度 0..1))`，否则返回 None。
    pub fn push(&mut self, samples: &[f32]) -> Option<([f32; BAND_COUNT], f32)> {
        if samples.is_empty() {
            return None;
        }
        self.pending.extend_from_slice(samples);
        let n = self.pending.len() / self.block;
        if n == 0 {
            return None;
        }
        let block = self.block;
        let mut agg = [0f32; BAND_COUNT];
        for b in 0..n {
            let blk = &self.pending[b * block..(b + 1) * block];
            let mut sums = [0f64; BAND_COUNT];
            for &x in blk {
                let xf = f64::from(x);
                for i in 0..BAND_COUNT {
                    let (b0, b2, a1, a2) = self.coef[i];
                    let st = &mut self.state[i];
                    let y = b0 * xf + b2 * st[1] - a1 * st[2] - a2 * st[3];
                    st[1] = st[0];
                    st[0] = xf;
                    st[3] = st[2];
                    st[2] = y;
                    sums[i] += y * y;
                }
            }
            for i in 0..BAND_COUNT {
                agg[i] += (sums[i] / block as f64).sqrt() as f32;
            }
        }
        self.pending.drain(..n * block);
        let inv = 1.0 / n as f32;
        for v in &mut agg {
            *v *= inv;
        }
        let top = agg.iter().copied().fold(0.0f32, f32::max);
        self.gref = top.max(self.gref * 0.90).max(0.004);
        let mut vals = [0.0f32; BAND_COUNT];
        for i in 0..BAND_COUNT {
            let v = agg[i];
            let s_abs = (v / self.gref).powf(0.75).min(1.0);
            let rel = v / self.avg[i].max(1e-4);
            let dyn_gain = (rel / 1.6).min(1.0);
            vals[i] = (0.70 * s_abs + 0.30 * dyn_gain).clamp(0.0, 1.0);
            self.avg[i] += (v - self.avg[i]) * 0.12;
        }
        if self.noise <= 0.0 {
            self.noise = top.max(1e-5);
        } else if top < self.noise {
            self.noise += (top - self.noise) * 0.35;
        } else {
            self.noise += (top - self.noise).min(self.noise * 0.02 + 1e-7);
        }
        let span = (self.noise * 6.0).max(2e-4);
        self.loudness = ((top - self.noise * 1.3) / span).clamp(0.0, 1.0);
        Some((vals, self.loudness))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rms_f32_is_zero_for_silence_and_half_for_square_wave() {
        assert_eq!(rms_f32(&[]), 0.0);
        assert_eq!(rms_f32(&[0.0, 0.0, 0.0]), 0.0);
        let half = rms_f32(&[0.5, -0.5, 0.5, -0.5]);
        assert!((half - 0.5).abs() < 1e-5, "rms={half}");
        let sine: Vec<f32> = (0..1600)
            .map(|i| (i as f32 / 1600.0 * std::f32::consts::TAU * 5.0).sin() * 0.8)
            .collect();
        let r = rms_f32(&sine);
        assert!((r - 0.8 / 2.0_f32.sqrt()).abs() < 0.02, "rms={r}");
    }

    #[test]
    fn f32_to_s16le_clamps_and_encodes_little_endian() {
        let bytes = f32_to_s16le(&[0.0, 0.5, -1.0, 2.0, -2.0]);
        assert_eq!(bytes.len(), 10);
        let vals: Vec<i16> = bytes.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(vals[0], 0);
        assert!(vals[1] == 16384 || vals[1] == 16383);
        assert_eq!(vals[2], -32767);
        assert_eq!(vals[3], 32767);
        assert_eq!(vals[4], -32767);
    }

    fn sine(freq: f32, amp: f32, fs: u32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| (i as f32 / fs as f32 * std::f32::consts::TAU * freq).sin() * amp)
            .collect()
    }

    #[test]
    fn bands_is_silent_for_zero_and_sub_block_input() {
        let mut b = Bands::new(16_000);
        assert_eq!(b.block_samples(), 800);
        assert!(b.push(&[0.0f32; 100]).is_none());
        let (vals, loud) = b.push(&[0.0f32; 700]).expect("block completes");
        assert_eq!(vals, [0.0; BAND_COUNT]);
        assert_eq!(loud, 0.0);
        assert_eq!(b.loudness(), 0.0);
    }

    #[test]
    fn bands_picks_the_matching_center_frequency() {
        let fs = 16_000u32;
        let mut b = Bands::new(fs);
        // 先喂 4 块静音让底噪落到地板（旧版语义：恒定不间断的声被当底噪，响度归 0）。
        for _ in 0..4 {
            let _ = b.push(&[0.0f32; 800]);
        }
        // 再喂 8 块 1 kHz 正弦：起音后响度应拉满，各段 avg 也完成自适应。
        let mut last = None;
        for _ in 0..8 {
            last = b.push(&sine(1000.0, 0.5, fs, 800));
        }
        let (vals, loud) = last.expect("full block");
        assert!(vals[2] > 0.9, "1000 Hz band must dominate, got {vals:?}");
        assert!(vals[2] > vals[0] + 0.5 && vals[2] > vals[4] + 0.5, "{vals:?}");
        assert!(loud > 0.5, "loudness={loud}");
        assert!(vals.iter().all(|v| (0.0..=1.0).contains(v)), "{vals:?}");
    }

    #[test]
    fn bands_uses_configured_sample_rate_and_aggregates_multiple_blocks() {
        let fs = 48_000u32;
        let mut b = Bands::new(fs);
        assert_eq!(b.rate(), fs);
        assert_eq!(b.block_samples(), fs as usize / 20);
        // 一次喂 3 块 125 Hz 正弦（0.15 s）：窗口聚合后低频段最响。
        let input = sine(125.0, 0.4, fs, b.block_samples() * 3 * 20);
        let (vals, _loud) = b.push(&input).expect("three+ blocks");
        assert!(vals[0] > vals[2] + 0.3, "125 Hz band must dominate, got {vals:?}");
    }

    /// 真设备探针：需要麦克风与可用 WASAPI 设备，默认不跑（`--ignored` 手动执行）。
    #[test]
    #[ignore = "requires a real recording device"]
    fn audio_recorder_captures_default_input() {
        let rec = AudioRecorder::start().expect("default input device must open");
        println!("device rate={} channels={}", rec.device_rate, rec.device_channels);
        std::thread::sleep(Duration::from_millis(700));
        let out = rec.stop().expect("stop must succeed");
        let seconds = out.frames as f64 / TARGET_RATE as f64;
        println!("captured frames={} seconds={:.3} truncated={}", out.frames, seconds, out.truncated);
        assert!(out.device_rate > 0 && out.device_channels >= 1);
        assert!(seconds > 0.2, "expected >0.2s captured, got {seconds}");
        assert!(!out.pcm_s16le.is_empty());
    }
}
