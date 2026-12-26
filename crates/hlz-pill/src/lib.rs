//! 录音胶囊悬浮窗（原生 Win32，无第三方依赖）—— 旧版「黑色长条 glass-dark」逐项移植。
//!
//! 规格与旧版 `pill_overlay.py` / `pill.py` 对齐：
//! - 窗口 134×46，圆角 22；深灰底 `#26282a`、白条 `#f4f4f6`；整窗 70% 不透明度；`#010203` 作色键。
//! - 五根圆头竖条（宽 2、中心距 6）：录音时按五段频段起伏；静音（柱高 0）时缩成五个圆点（半径 1.95）。
//! - 转写中（busy）：高亮从左到右循环（1 秒一趟）；其余状态：五根等长（半高 11.5）。
//! - 出现无淡入；隐藏时整窗 0.70→0 线性 200ms，白条在前 110ms 先暗成底色。
//! - 位置：鼠标所在显示器工作区底部居中，距底 `margin` 像素；置顶、不抢焦点、鼠标穿透、不进任务栏。
//!
//! 分层：`PillModel` 是纯逻辑（时间由参数传入，可离线单测）；`render_bgra` 是纯渲染；
//! `win_impl` 只负责窗口、消息循环与把渲染结果 BitBlt 上屏。

use std::array;

/// 胶囊宽度（物理像素，74 DPI 下的逻辑像素）。
pub const WIDTH: i32 = 134;
/// 胶囊高度。
pub const HEIGHT: i32 = 46;
/// 圆角半径。
pub const RADIUS: f32 = 22.0;
/// 整窗不透明度（旧版 `DARK_ALPHA`）。
pub const WINDOW_ALPHA: f64 = 0.70;
/// 整窗淡出总时长（毫秒）。
pub const FADE_MS: u64 = 200;
/// 白条先暗成底色所用的时长（毫秒）。
pub const BAR_FADE_MS: u64 = 110;
/// 重绘周期（毫秒），约 60fps（旧版 rec_tick 约 20ms 一帧）。
pub const FRAME_MS: u32 = 16;
/// 声波柱数量。
pub const BARS: usize = 5;
/// 柱宽（像素）。
pub const BAR_W: f32 = 2.0;
/// 柱间空隙（像素）；中心距 = 2 + 4 = 6。
pub const BAR_GAP: f32 = 4.0;
/// 静止柱半高（像素）。
pub const BAR_IDLE: f32 = 11.5;
/// 圆点状态（柱高 0）时的圆点半径（像素）。
pub const DOT_RADIUS: f32 = 1.95;

/// 每根柱子回落的时间常数（秒）：中间最慢，两边快。
const REL_S: [f32; BARS] = [0.150, 0.200, 0.270, 0.200, 0.150];
/// 柱高轮廓：中间最高，两侧对称降低。
const ENV: [f32; BARS] = [0.45, 0.72, 1.00, 0.72, 0.45];

/// 胶囊底色（R, G, B）。
pub const BODY_RGB: [u8; 3] = [0x26, 0x28, 0x2a];
/// 声波柱颜色（R, G, B）。
pub const INK_RGB: [u8; 3] = [0xf4, 0xf4, 0xf6];
/// 色键颜色（R, G, B）：形状外的像素必须严格等于它。
pub const KEY_RGB: [u8; 3] = [0x01, 0x02, 0x03];

/// 胶囊显示状态。旧版 kind 的对应关系：rec/busy/warn/err/ok/info/cancel。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum PillState {
    Hidden = 0,
    Recording = 1,
    /// 转写中 = 旧版 busy（从左到右扫光）。
    Transcribing = 2,
    Error = 3,
    /// 旧版 info（静态五根）。
    Idle = 4,
    /// 旧版 ok（静态五根，默认停 600ms 后淡出）。
    Ok = 5,
    /// 旧版 warn（静态五根）。
    Warn = 6,
    /// 旧版 cancel（静态五根）。
    Cancel = 7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Anim {
    Rec,
    Busy,
    Static,
}

impl PillState {
    #[must_use]
    pub fn from_code(code: u32) -> Self {
        match code {
            1 => Self::Recording,
            2 => Self::Transcribing,
            3 => Self::Error,
            4 => Self::Idle,
            5 => Self::Ok,
            6 => Self::Warn,
            7 => Self::Cancel,
            _ => Self::Hidden,
        }
    }

    fn anim(self) -> Anim {
        match self {
            Self::Recording => Anim::Rec,
            Self::Transcribing => Anim::Busy,
            _ => Anim::Static,
        }
    }
}

/// `PillModel::tick` 的返回：窗口层据此决定隐藏、调不透明度、是否重绘。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tick {
    /// 本次 tick 后窗口应隐藏（淡出刚好走完）。
    pub hide_now: bool,
    /// 当前整窗不透明度（0..1）。
    pub alpha: f64,
    /// 是否需要重绘一帧。
    pub repaint: bool,
}

fn round2(x: f64) -> f32 {
    ((x * 100.0).round() / 100.0) as f32
}

/// 胶囊动画与生命周期的纯逻辑模型。时间统一用「秒」（可与 `time.time()` 对齐）。
#[derive(Debug, Clone)]
pub struct PillModel {
    state: PillState,
    visible: bool,
    /// 自动隐藏时刻（秒）；`None` = 不自动隐藏（录音/转写中）。
    deadline: Option<f64>,
    /// 动画相位（秒）。
    phase: f64,
    hs_cur: [f32; BARS],
    hs_t: f64,
    heights: [f32; BARS],
    lvl: f32,
    lvl_t: Option<f64>,
    lvl_max: f32,
    lvl_calls: u32,
    floor: f32,
    bands: [f32; BARS],
    bands_t: Option<f64>,
    bands_ok: bool,
    alpha: f64,
    bar_alpha: f32,
    fading: bool,
    fade_t0: f64,
    alpha0: f64,
    bar_a0: f32,
}

impl Default for PillModel {
    fn default() -> Self {
        Self::new()
    }
}

impl PillModel {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: PillState::Hidden,
            visible: false,
            deadline: None,
            phase: 0.0,
            hs_cur: [BAR_IDLE; BARS],
            hs_t: 0.0,
            heights: [BAR_IDLE; BARS],
            lvl: 0.0,
            lvl_t: None,
            lvl_max: 0.0,
            lvl_calls: 0,
            floor: 0.045,
            bands: [0.0; BARS],
            bands_t: None,
            bands_ok: false,
            alpha: 1.0,
            bar_alpha: 1.0,
            fading: false,
            fade_t0: 0.0,
            alpha0: 0.0,
            bar_a0: 1.0,
        }
    }

    #[must_use]
    pub fn state(&self) -> PillState {
        self.state
    }

    #[must_use]
    pub fn visible(&self) -> bool {
        self.visible
    }

    #[must_use]
    pub fn fading(&self) -> bool {
        self.fading
    }

    /// 当前整窗不透明度（0..1）。
    #[must_use]
    pub fn alpha(&self) -> f64 {
        self.alpha
    }

    /// 白条自身混入权重（淡出时先于整窗降到 0）。
    #[must_use]
    pub fn bar_alpha(&self) -> f32 {
        self.bar_alpha
    }

    /// 最近一次算好的柱半高（已 0.25px 量化），供渲染直接使用。
    #[must_use]
    pub fn heights(&self) -> [f32; BARS] {
        self.heights
    }

    /// 显示一个新状态并重置本轮动画（对应旧版 `show()`）。
    /// `hold_ms > 0` 时到点自动淡出；`0` 表示一直显示到下一次 `show`/`hide`。
    pub fn show(&mut self, state: PillState, hold_ms: u64, now: f64) {
        if state == PillState::Hidden {
            self.hide(now);
            return;
        }
        self.state = state;
        self.deadline = if hold_ms > 0 { Some(now + hold_ms as f64 / 1000.0) } else { None };
        self.phase = now;
        self.alpha = WINDOW_ALPHA;
        self.bar_alpha = 1.0;
        self.fading = false;
        self.hs_cur = [BAR_IDLE; BARS];
        self.hs_t = now;
        self.lvl = 0.0;
        self.lvl_max = 0.0;
        self.lvl_calls = 0;
        self.bands = [0.0; BARS];
        self.bands_ok = false;
        self.visible = true;
        self.update_heights(now);
    }

    /// 喂入实时音量响度（0..1，旧版 `Bands.loudness`）：快起（30ms）慢落（180ms），
    /// 并维护自适应底噪 `floor`（旧版 `set_level`）。
    pub fn set_level(&mut self, v: f32, now: f64) {
        let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        let dt = match self.lvl_t {
            Some(t) => (now - t).clamp(0.001, 0.25),
            None => 0.001,
        };
        self.lvl_t = Some(now);
        let tau = if v > self.lvl { 0.030 } else { 0.180 };
        let k = (dt / tau).min(1.0) as f32;
        self.lvl += (v - self.lvl) * k;
        self.lvl_calls = self.lvl_calls.saturating_add(1);
        if v > self.lvl_max {
            self.lvl_max = v;
        }
        if v < self.floor {
            self.floor += (v - self.floor) * (dt / 0.080).min(1.0) as f32;
        } else {
            self.floor += ((dt * 0.03) as f32).min(0.002);
        }
        self.floor = self.floor.clamp(0.0, 0.35);
    }

    /// 喂入五段频段能量（低→高，0..1；旧版 `set_bands`）：起 40ms，落各自不同。
    pub fn set_bands(&mut self, bs: &[f32; BARS], now: f64) {
        let dt = match self.bands_t {
            Some(t) => (now - t).clamp(0.001, 0.25),
            None => 0.001,
        };
        self.bands_t = Some(now);
        let mut out = [0.0f32; BARS];
        for i in 0..BARS {
            let b = if bs[i].is_finite() { bs[i].clamp(0.0, 1.0) } else { 0.0 };
            let a = self.bands[i];
            let tau = if b > a { 0.040 } else { REL_S[i] as f64 };
            let k = (dt / tau).min(1.0) as f32;
            out[i] = a + (b - a) * k;
        }
        self.bands = out;
        self.bands_ok = true;
    }

    /// 目标柱半高（未平滑）：录音按五段频段起伏；转写中从左到右循环；其余静止 11.5。
    #[must_use]
    pub fn bar_target(&self) -> [f32; BARS] {
        match self.state.anim() {
            Anim::Rec => {
                if self.bands_ok {
                    // 五段相对能量必须配合绝对响度：太静（或五段都低）就退回五个圆点。
                    let mx = self.bands.iter().copied().fold(0.0f32, f32::max);
                    if self.lvl < 0.02 || mx < 0.03 {
                        return [0.0; BARS];
                    }
                    let scale = 0.45 + 0.55 * (self.lvl * 2.2).min(1.0);
                    return array::from_fn(|i| {
                        let h = 3.2 + 13.3 * self.bands[i].powf(0.55) * scale;
                        round2(f64::from((h * ENV[i]).clamp(0.0, 16.5)))
                    });
                }
                let span = f64::from((1.0 - self.floor * 1.6).max(0.12));
                let e = (f64::from(self.lvl) - f64::from(self.floor) * 1.6).max(0.0) / span;
                if e < 0.03 {
                    if self.lvl_calls > 20 && self.lvl_max < 0.004 {
                        // 电平接口恒 0（设备异常）：退回轻柔正弦，别让胶囊变成一根死柱。
                        let ph = self.phase;
                        return array::from_fn(|i| {
                            let x = ph * (1.15 + 0.13 * i as f64) + i as f64 * 1.35;
                            f64::from((11.5 + 5.5 * (2.4 * x.sin()).tanh()).clamp(6.0, 16.5)) as f32
                        });
                    }
                    return [0.0; BARS];
                }
                // 有音量但拿不到频段：五根统一高度，整体随音量起伏并带轻微摆动。
                let base = 3.4 + 13.0 * (e * 3.0).min(1.0).powf(0.6);
                let wob = (e * 3.0).min(1.0);
                let ph = self.phase;
                array::from_fn(|i| {
                    let amp = 0.35 + 0.65 * (i % 3) as f64 / 2.0;
                    let v = base + 1.6 * wob * (ph * 9.0 + i as f64 * 1.9).sin() * amp;
                    round2(v.clamp(0.0, 16.5))
                })
            }
            Anim::Busy => {
                // 只从左到右循环、不折返：1 秒一趟。
                let pos = (self.phase % 1.0) * (BARS - 1) as f64;
                array::from_fn(|i| {
                    let v = 6.0 + 11.0 * (1.0 - (i as f64 - pos).abs() / (BARS as f64 * 0.62)).max(0.0);
                    round2(v)
                })
            }
            Anim::Static => [BAR_IDLE; BARS],
        }
    }

    fn update_heights(&mut self, now: f64) {
        let tgt = self.bar_target();
        let dt = (now - self.hs_t).clamp(0.001, 0.25);
        self.hs_t = now;
        let k = (dt / 0.070).min(1.0) as f32;
        for i in 0..BARS {
            self.hs_cur[i] += (tgt[i] - self.hs_cur[i]) * k;
        }
        self.heights = array::from_fn(|i| (self.hs_cur[i] * 4.0).round() / 4.0);
    }

    /// 推进动画时钟、自动隐藏与淡出。窗口层按返回值执行。
    pub fn tick(&mut self, now: f64) -> Tick {
        if !self.visible {
            return Tick { hide_now: false, alpha: self.alpha, repaint: false };
        }
        if !self.fading {
            if let Some(dl) = self.deadline {
                if now > dl {
                    self.start_fade(now);
                }
            }
        }
        if self.fading {
            let t = (now - self.fade_t0).max(0.0);
            let dur = FADE_MS as f64 / 1000.0;
            self.alpha = (self.alpha0 * (1.0 - t / dur).max(0.0)).max(0.0);
            let bar_s = (BAR_FADE_MS as f64 / 1000.0).min(dur * 0.6);
            self.bar_alpha = self.bar_a0 * (1.0 - t / bar_s).clamp(0.0, 1.0) as f32;
            if t >= dur {
                self.hide_now();
                return Tick { hide_now: true, alpha: 0.0, repaint: false };
            }
            self.phase = now;
            self.update_heights(now);
            return Tick { hide_now: false, alpha: self.alpha, repaint: true };
        }
        self.phase = now;
        self.update_heights(now);
        Tick { hide_now: false, alpha: self.alpha, repaint: true }
    }

    /// 立即隐藏（对应旧版 `hide()`）：可见且未淡完就启动淡出，否则直接隐去。
    pub fn hide(&mut self, now: f64) {
        self.deadline = None;
        if self.visible && (self.fading || self.alpha > 0.02) {
            if !self.fading {
                self.start_fade(now);
            }
            return;
        }
        self.hide_now();
    }

    fn start_fade(&mut self, now: f64) {
        if self.fading {
            return;
        }
        self.fading = true;
        self.bar_a0 = self.bar_alpha.clamp(0.0, 1.0);
        self.alpha0 = WINDOW_ALPHA;
        self.fade_t0 = now;
        self.alpha = self.alpha0;
    }

    fn hide_now(&mut self) {
        self.deadline = None;
        self.visible = false;
        self.fading = false;
        self.alpha = 1.0;
        self.state = PillState::Hidden;
    }
}

#[inline]
fn in_round_rect(x: f32, y: f32) -> bool {
    let (cx, cy) = (WIDTH as f32 * 0.5, HEIGHT as f32 * 0.5);
    let qx = (x - cx).abs() - (cx - RADIUS);
    let qy = (y - cy).abs() - (cy - RADIUS);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    let d = (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - RADIUS;
    d <= 0.0
}

#[inline]
fn in_bar(x: f32, y: f32, i: usize, hh: f32) -> bool {
    let step = BAR_W + BAR_GAP;
    let cx = WIDTH as f32 * 0.5 + (i as f32 - (BARS as f32 - 1.0) * 0.5) * step;
    let cy = HEIGHT as f32 * 0.5;
    if hh * 4.0 <= 1.0 {
        // 没声音：只画一个圆点。
        let dx = x - cx;
        let dy = y - cy;
        dx * dx + dy * dy <= DOT_RADIUS * DOT_RADIUS
    } else {
        // 圆头竖条：宽 2 的线段 + 半径 1 的圆头（等价于圆角胶囊）。
        let dx = x - cx;
        let dy = ((y - cy).abs() - hh).max(0.0);
        dx * dx + dy * dy <= 1.0
    }
}

/// 把一帧渲染成 134×46 的 32bpp BGRA 像素（可直接拷进自顶向下 DIB）。
///
/// 算法与旧版一致：4× 超采样求覆盖率 → 白条按覆盖率与底色混合 → 形状外填色键。
/// `heights` 是五根柱的半高（像素，已量化）；`bar_alpha` 是白条自身权重（淡出时先降）。
#[must_use]
pub fn render_bgra(bar_alpha: f32, heights: &[f32; BARS]) -> Vec<u8> {
    const SS: usize = 4;
    const SUB: usize = SS * SS;
    const INV: f32 = 1.0 / SS as f32;
    let (w, h) = (WIDTH as usize, HEIGHT as usize);
    let mut out = vec![0u8; w * h * 4];
    let alpha = bar_alpha.clamp(0.0, 1.0);
    let body = [f32::from(BODY_RGB[0]), f32::from(BODY_RGB[1]), f32::from(BODY_RGB[2])];
    let ink = [f32::from(INK_RGB[0]), f32::from(INK_RGB[1]), f32::from(INK_RGB[2])];
    for iy in 0..h {
        for ix in 0..w {
            let mut mk = 0u32;
            let mut mb = 0u32;
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = ix as f32 + (sx as f32 + 0.5) * INV;
                    let y = iy as f32 + (sy as f32 + 0.5) * INV;
                    if in_round_rect(x, y) {
                        mk += 1;
                    }
                    let mut hit = false;
                    for (i, hh) in heights.iter().enumerate() {
                        if in_bar(x, y, i, *hh) {
                            hit = true;
                            break;
                        }
                    }
                    if hit {
                        mb += 1;
                    }
                }
            }
            let off = (iy * w + ix) * 4;
            if mk == 0 {
                // 形状外：色键（B, G, R）。
                out[off] = KEY_RGB[2];
                out[off + 1] = KEY_RGB[1];
                out[off + 2] = KEY_RGB[0];
            } else {
                let mb = (mb as f32 / SUB as f32) * alpha;
                for c in 0..3 {
                    // body/ink 按 R,G,B 存放；DIB 是 B,G,R，倒序写入。
                    let v = (body[c] * (1.0 - mb) + ink[c] * mb).round().clamp(0.0, 255.0) as u8;
                    out[off + 2 - c] = v;
                }
            }
            out[off + 3] = 0;
        }
    }
    out
}

#[cfg(windows)]
mod win_impl {
    use super::*;
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::sync::{Mutex, MutexGuard, OnceLock};
    use std::thread::JoinHandle;
    use std::time::{Instant, SystemTime, UNIX_EPOCH};

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassExW(wc: *const WndClassExW) -> u16;
        fn UnregisterClassW(class_name: *const u16, h_instance: isize) -> i32;
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: isize,
            menu: isize,
            h_instance: isize,
            param: *mut c_void,
        ) -> isize;
        fn DefWindowProcW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn PostQuitMessage(code: i32);
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
        fn SetTimer(hwnd: isize, id: usize, elapse: u32, timer_proc: isize) -> usize;
        fn KillTimer(hwnd: isize, id: usize) -> i32;
        fn InvalidateRect(hwnd: isize, rect: *const Rect, erase: i32) -> i32;
        fn SetLayeredWindowAttributes(hwnd: isize, key: u32, alpha: u8, flags: u32) -> i32;
        fn BeginPaint(hwnd: isize, ps: *mut PaintStruct) -> isize;
        fn EndPaint(hwnd: isize, ps: *const PaintStruct) -> i32;
        fn LoadCursorW(h_instance: isize, name: isize) -> isize;
        fn GetWindowRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn GetCursorPos(pt: *mut Point) -> i32;
        fn MonitorFromPoint(pt: Point, flags: u32) -> isize;
        fn GetMonitorInfoW(monitor: isize, mi: *mut MonitorInfo) -> i32;
        fn GetSystemMetrics(index: i32) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: isize) -> isize;
        fn SelectObject(hdc: isize, obj: isize) -> isize;
        fn DeleteObject(obj: isize) -> i32;
        fn DeleteDC(hdc: isize) -> i32;
        fn BitBlt(dst: isize, x: i32, y: i32, w: i32, h: i32, src: isize, sx: i32, sy: i32, rop: u32) -> i32;
        fn CreateDIBSection(
            hdc: isize,
            bmi: *const BitmapInfo,
            usage: u32,
            bits: *mut *mut c_void,
            section: isize,
            offset: u32,
        ) -> isize;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> isize;
        fn GetLastError() -> u32;
    }

    const WS_POPUP: u32 = 0x8000_0000;
    const WS_EX_TOPMOST: u32 = 0x0000_0008;
    const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
    const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
    const WS_EX_LAYERED: u32 = 0x0008_0000;
    const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
    const LWA_COLORKEY: u32 = 0x0000_0001;
    const LWA_ALPHA: u32 = 0x0000_0002;
    const SW_HIDE: i32 = 0;
    const HWND_TOPMOST: isize = -1;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_SHOWWINDOW: u32 = 0x0040;
    const WM_DESTROY: u32 = 0x0002;
    const WM_CLOSE: u32 = 0x0010;
    const WM_PAINT: u32 = 0x000F;
    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_TIMER: u32 = 0x0113;
    const WM_NCHITTEST: u32 = 0x0084;
    const WM_MOUSEACTIVATE: u32 = 0x0021;
    const WM_APP_STATE: u32 = 0x8001;
    const WM_APP_KICK: u32 = 0x8002;
    const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;
    const SRCCOPY: u32 = 0x00CC_0020;
    const DIB_RGB_COLORS: u32 = 0;
    const IDC_ARROW: isize = 32512;
    const TIMER_ID: usize = 1;
    const MONITOR_DEFAULTTONEAREST: u32 = 2;

    const fn rgb(r: u8, g: u8, b: u8) -> u32 {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    /// 色键 `#010203` 的 COLORREF。
    const KEY_COLOR: u32 = rgb(KEY_RGB[0], KEY_RGB[1], KEY_RGB[2]);

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        rc_monitor: Rect,
        rc_work: Rect,
        dw_flags: u32,
    }

    #[repr(C)]
    struct Msg {
        hwnd: isize,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt_x: i32,
        pt_y: i32,
    }

    impl Default for Msg {
        fn default() -> Self {
            Self { hwnd: 0, message: 0, wparam: 0, lparam: 0, time: 0, pt_x: 0, pt_y: 0 }
        }
    }

    #[repr(C)]
    struct PaintStruct {
        hdc: isize,
        f_erase: i32,
        rc_paint: Rect,
        f_restore: i32,
        f_inc_update: i32,
        reserved: [u8; 32],
    }

    impl Default for PaintStruct {
        fn default() -> Self {
            Self {
                hdc: 0,
                f_erase: 0,
                rc_paint: Rect::default(),
                f_restore: 0,
                f_inc_update: 0,
                reserved: [0; 32],
            }
        }
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: u32,
        size_image: u32,
        x_pels_per_meter: i32,
        y_pels_per_meter: i32,
        clr_used: u32,
        clr_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        header: BitmapInfoHeader,
        colors: [u32; 1],
    }

    type WndProc = unsafe extern "system" fn(isize, u32, usize, isize) -> isize;

    #[repr(C)]
    struct WndClassExW {
        cb_size: u32,
        style: u32,
        wnd_proc: Option<WndProc>,
        cls_extra: i32,
        wnd_extra: i32,
        h_instance: isize,
        h_icon: isize,
        h_cursor: isize,
        hbr_background: isize,
        menu_name: *const u16,
        class_name: *const u16,
        h_icon_sm: isize,
    }

    // 全局唯一的胶囊模型：主线程喂状态/电平/频段，UI 线程按定时器推进并绘制。
    static MODEL: Mutex<PillModel> = Mutex::new(PillModel::new());
    static MARGIN: AtomicI32 = AtomicI32::new(96);

    fn model() -> MutexGuard<'static, PillModel> {
        MODEL.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// 自 UNIX_EPOCH 起的秒（f64），单调推进；用于与旧版 `time.time()` 对齐的相位。
    fn now_secs() -> f64 {
        static BASE: OnceLock<(Instant, f64)> = OnceLock::new();
        let (inst, wall) = *BASE.get_or_init(|| {
            let wall = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0.0, |d| d.as_secs_f64());
            (Instant::now(), wall)
        });
        wall + inst.elapsed().as_secs_f64()
    }

    fn wide_z(text: &str) -> Vec<u16> {
        let mut v: Vec<u16> = text.encode_utf16().collect();
        v.push(0);
        v
    }

    fn alpha_byte(alpha: f64) -> u8 {
        (alpha.clamp(0.0, 1.0) * 255.0) as u8
    }

    /// 胶囊左上角坐标：鼠标所在显示器工作区底部居中，距底 `margin`，夹在虚拟屏内。
    fn origin(margin: i32) -> (i32, i32) {
        unsafe {
            let mut vx = GetSystemMetrics(76);
            let mut vy = GetSystemMetrics(77);
            let mut vw = GetSystemMetrics(78);
            let mut vh = GetSystemMetrics(79);
            if vw < 200 || vh < 200 {
                vx = 0;
                vy = 0;
                vw = GetSystemMetrics(0);
                vh = GetSystemMetrics(1);
            }
            let (mut mx, mut my, mut mw, mut mh) = (vx, vy, vw, vh);
            let mut pt = Point::default();
            if GetCursorPos(&mut pt) != 0 {
                let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
                if hmon != 0 {
                    let mut mi = MonitorInfo {
                        cb_size: std::mem::size_of::<MonitorInfo>() as u32,
                        rc_monitor: Rect::default(),
                        rc_work: Rect::default(),
                        dw_flags: 0,
                    };
                    if GetMonitorInfoW(hmon, &mut mi) != 0 {
                        mx = mi.rc_work.left;
                        my = mi.rc_work.top;
                        mw = mi.rc_work.right - mi.rc_work.left;
                        mh = mi.rc_work.bottom - mi.rc_work.top;
                    }
                }
            }
            let inside = vx <= mx && mx + mw <= vx + vw && vy <= my && my + mh <= vy + vh;
            if !inside || mw < 200 || mh < 200 {
                mx = vx;
                my = vy;
                mw = vw;
                mh = vh;
            }
            let mut gx = mx + (mw - WIDTH).max(0) / 2;
            let mut gy = my + (mh - HEIGHT - margin).max(0);
            gx = gx.clamp(vx, (vx + vw - WIDTH).max(vx));
            gy = gy.clamp(vy, (vy + vh - HEIGHT).max(vy));
            (gx, gy)
        }
    }

    unsafe fn show_window(hwnd: isize) {
        MARGIN.load(Ordering::SeqCst);
        let (gx, gy) = origin(MARGIN.load(Ordering::SeqCst));
        SetWindowPos(hwnd, HWND_TOPMOST, gx, gy, WIDTH, HEIGHT, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let a = alpha_byte(model().alpha());
        SetLayeredWindowAttributes(hwnd, KEY_COLOR, a, LWA_COLORKEY | LWA_ALPHA);
        SetTimer(hwnd, TIMER_ID, FRAME_MS, 0);
        InvalidateRect(hwnd, ptr::null(), 0);
    }

    unsafe fn on_tick(hwnd: isize) {
        let tk = model().tick(now_secs());
        if tk.hide_now {
            ShowWindow(hwnd, SW_HIDE);
            KillTimer(hwnd, TIMER_ID);
            return;
        }
        if !tk.repaint {
            return;
        }
        SetLayeredWindowAttributes(hwnd, KEY_COLOR, alpha_byte(tk.alpha), LWA_COLORKEY | LWA_ALPHA);
        InvalidateRect(hwnd, ptr::null(), 0);
    }

    unsafe fn paint(hwnd: isize) {
        let mut ps = PaintStruct::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        if hdc == 0 {
            return;
        }
        draw_frame(hdc);
        EndPaint(hwnd, &ps);
    }

    unsafe fn draw_frame(hdc: isize) {
        let (bar_alpha, heights) = {
            let m = model();
            (m.bar_alpha(), m.heights())
        };
        let pixels = render_bgra(bar_alpha, &heights);
        let mem = CreateCompatibleDC(hdc);
        if mem == 0 {
            return;
        }
        let bi = BitmapInfo {
            header: BitmapInfoHeader {
                size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                width: WIDTH,
                height: -HEIGHT, // 负数 = 自顶向下
                planes: 1,
                bit_count: 32,
                compression: 0, // BI_RGB
                size_image: 0,
                x_pels_per_meter: 0,
                y_pels_per_meter: 0,
                clr_used: 0,
                clr_important: 0,
            },
            colors: [0],
        };
        let mut bits: *mut c_void = ptr::null_mut();
        let dib = CreateDIBSection(mem, &bi, DIB_RGB_COLORS, &mut bits, 0, 0);
        if dib != 0 && !bits.is_null() && pixels.len() <= (WIDTH as usize) * (HEIGHT as usize) * 4 {
            ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u8>(), pixels.len());
            let old = SelectObject(mem, dib);
            BitBlt(hdc, 0, 0, WIDTH, HEIGHT, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
        }
        if dib != 0 {
            DeleteObject(dib);
        }
        DeleteDC(mem);
    }

    unsafe extern "system" fn wnd_proc(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize {
        match msg {
            WM_PAINT => {
                paint(hwnd);
                0
            }
            WM_ERASEBKGND => 1,
            WM_NCHITTEST => -1, // HTTRANSPARENT：鼠标穿透
            WM_MOUSEACTIVATE => 3, // MA_NOACTIVATE：不抢焦点
            WM_TIMER => {
                on_tick(hwnd);
                0
            }
            WM_APP_STATE => {
                let state = PillState::from_code(wparam as u32);
                if state == PillState::Hidden {
                    on_tick(hwnd);
                } else {
                    show_window(hwnd);
                }
                0
            }
            WM_APP_KICK => {
                on_tick(hwnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub struct Pill {
        hwnd: isize,
        join: Option<JoinHandle<()>>,
    }

    impl Pill {
        /// 在鼠标所在显示器底部居中创建胶囊窗口（初始隐藏）。`margin` 为距工作区底部的像素。
        pub fn start(margin: i32) -> Result<Self, String> {
            MARGIN.store(margin, Ordering::SeqCst);
            let (tx, rx) = std::sync::mpsc::channel::<Result<isize, String>>();
            let join = std::thread::Builder::new()
                .name("hlz-pill-ui".to_string())
                .spawn(move || ui_thread(margin, tx))
                .map_err(|e| format!("创建胶囊窗口线程失败: {e}"))?;
            let hwnd = rx.recv().map_err(|_| "胶囊窗口线程意外退出".to_string())??;
            Ok(Self { hwnd, join: Some(join) })
        }

        /// 显示一个状态（旧版 `show`）。`hold_ms > 0` 时到点自动淡出。
        pub fn show(&self, state: PillState, hold_ms: u64) {
            let now = now_secs();
            {
                let mut m = model();
                m.show(state, hold_ms, now);
            }
            unsafe {
                PostMessageW(self.hwnd, WM_APP_STATE, state as usize, 0);
            }
        }

        /// 喂入实时响度（0..1，录音时约 20–30ms 一次）。
        pub fn set_level(&self, level: f32) {
            let now = now_secs();
            model().set_level(level, now);
        }

        /// 喂入五段频段能量（低→高，0..1）。
        pub fn set_bands(&self, bands: &[f32; BARS]) {
            let now = now_secs();
            model().set_bands(bands, now);
        }

        /// 隐藏（带 200ms 淡出）。
        pub fn hide(&self) {
            let now = now_secs();
            {
                let mut m = model();
                m.hide(now);
            }
            unsafe {
                PostMessageW(self.hwnd, WM_APP_KICK, 0, 0);
            }
        }

        /// 当前模型状态（测试/诊断用）。
        #[must_use]
        pub fn state(&self) -> PillState {
            model().state()
        }

        /// 读取当前窗口矩形（测试/诊断用）。
        #[must_use]
        pub fn rect(&self) -> Option<(i32, i32, i32, i32)> {
            unsafe {
                let mut r = Rect::default();
                if GetWindowRect(self.hwnd, &mut r) != 0 {
                    Some((r.left, r.top, r.right, r.bottom))
                } else {
                    None
                }
            }
        }
    }

    impl Drop for Pill {
        fn drop(&mut self) {
            unsafe {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }

    fn ui_thread(margin: i32, ready: std::sync::mpsc::Sender<Result<isize, String>>) {
        unsafe {
            let hinst = GetModuleHandleW(ptr::null());
            let class_name = wide_z("HlzPillWindowV2");
            let wc = WndClassExW {
                cb_size: std::mem::size_of::<WndClassExW>() as u32,
                style: 0,
                wnd_proc: Some(wnd_proc),
                cls_extra: 0,
                wnd_extra: 0,
                h_instance: hinst,
                h_icon: 0,
                h_cursor: LoadCursorW(0, IDC_ARROW),
                hbr_background: 0,
                menu_name: ptr::null(),
                class_name: class_name.as_ptr(),
                h_icon_sm: 0,
            };
            let atom = RegisterClassExW(&wc);
            if atom == 0 {
                let err = GetLastError();
                if err != ERROR_CLASS_ALREADY_EXISTS {
                    let _ = ready.send(Err(format!("注册胶囊窗口类失败: Win32 错误 {err}")));
                    return;
                }
            }
            let (gx, gy) = origin(margin);
            let ex_style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            let hwnd = CreateWindowExW(
                ex_style,
                class_name.as_ptr(),
                ptr::null(),
                WS_POPUP,
                gx,
                gy,
                WIDTH,
                HEIGHT,
                0,
                0,
                hinst,
                ptr::null_mut(),
            );
            if hwnd == 0 {
                let err = GetLastError();
                let _ = ready.send(Err(format!("创建胶囊窗口失败: Win32 错误 {err}")));
                return;
            }
            SetLayeredWindowAttributes(hwnd, KEY_COLOR, alpha_byte(WINDOW_ALPHA), LWA_COLORKEY | LWA_ALPHA);
            let _ = ready.send(Ok(hwnd));

            let mut msg = Msg::default();
            loop {
                let r = GetMessageW(&mut msg, 0, 0, 0);
                if r <= 0 {
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            UnregisterClassW(class_name.as_ptr(), hinst);
        }
    }
}

#[cfg(windows)]
pub use win_impl::Pill;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_codes_roundtrip() {
        for (code, state) in [
            (0u32, PillState::Hidden),
            (1, PillState::Recording),
            (2, PillState::Transcribing),
            (3, PillState::Error),
            (4, PillState::Idle),
            (5, PillState::Ok),
            (6, PillState::Warn),
            (7, PillState::Cancel),
            (99, PillState::Hidden),
        ] {
            assert_eq!(PillState::from_code(code), state);
        }
    }

    #[test]
    fn static_states_hold_five_even_bars() {
        let mut m = PillModel::new();
        m.show(PillState::Ok, 600, 100.0);
        assert!(m.visible());
        assert_eq!(m.heights(), [BAR_IDLE; BARS]);
        assert_eq!(m.bar_target(), [BAR_IDLE; BARS]);
        for st in [PillState::Warn, PillState::Error, PillState::Cancel, PillState::Idle] {
            m.show(st, 0, 101.0);
            assert_eq!(m.bar_target(), [BAR_IDLE; BARS], "{st:?}");
        }
    }

    #[test]
    fn busy_sweeps_left_to_right_once_per_second() {
        let mut m = PillModel::new();
        m.show(PillState::Transcribing, 0, 0.0);
        let t0 = m.bar_target();
        assert!((t0[0] - 17.0).abs() < 0.01, "{t0:?}");
        assert!((t0[4] - 6.0).abs() < 0.01, "{t0:?}");
        assert!(t0[0] > t0[1] && t0[1] > t0[4], "{t0:?}");
        // 相位 0.25s → 扫光走到第 2 根（index 1）：非对称，高点在左起第二根。
        m.show(PillState::Transcribing, 0, 0.25);
        let t1 = m.bar_target();
        assert!((t1[1] - 17.0).abs() < 0.01, "{t1:?}");
        assert!(t1[1] > t1[0] && t1[0] > t1[4], "{t1:?}");
        // 相位 0.75s → 走到第 4 根（index 3）。
        m.show(PillState::Transcribing, 0, 0.75);
        let t3 = m.bar_target();
        assert!((t3[3] - 17.0).abs() < 0.01, "{t3:?}");
        assert!(t3[3] > t3[2] && t3[2] > t3[1], "{t3:?}");
        // 1.0s 一整趟回到最左。
        m.show(PillState::Transcribing, 0, 1.0);
        assert!((m.bar_target()[0] - 17.0).abs() < 0.01);
    }

    #[test]
    fn silent_recording_shows_dots_and_sound_lifts_bars() {
        let mut m = PillModel::new();
        m.show(PillState::Recording, 0, 10.0);
        // 尚无频段数据、无音量 → 目标 0 → 五个圆点。
        assert_eq!(m.bar_target(), [0.0; BARS]);
        // 喂入响度与五段能量：首帧平滑刚起步，第二帧应明显抬起。
        m.set_level(0.8, 10.02);
        m.set_bands(&[0.6; BARS], 10.02);
        assert_eq!(m.bar_target(), [0.0; BARS], "单帧平滑尚不足以过门限");
        m.set_level(0.8, 10.052);
        m.set_bands(&[0.6; BARS], 10.052);
        let t = m.bar_target();
        assert!(t[2] > t[0] && t[0] > 0.0, "{t:?}");
        assert!((t[0] - t[4]).abs() < 0.01, "左右对称：{t:?}");
        // 平滑后高度按 0.25px 量化。
        let _ = m.tick(10.10);
        for h in m.heights() {
            assert!((h * 4.0 - (h * 4.0).round()).abs() < 1e-3, "h={h}");
        }
        // 响度回落到 0 → 目标回到 0（圆点）。
        for k in 0..20 {
            m.set_level(0.0, 10.2 + k as f64 * 0.033);
        }
        m.set_bands(&[0.0; BARS], 10.9);
        assert_eq!(m.bar_target(), [0.0; BARS]);
    }

    #[test]
    fn recording_without_bands_falls_back_to_sine_after_long_silence() {
        let mut m = PillModel::new();
        m.show(PillState::Recording, 0, 5.0);
        for k in 0..30 {
            m.set_level(0.0, 5.01 + k as f64 * 0.02);
        }
        let t = m.bar_target();
        assert!(t.iter().all(|v| (6.0..=16.5).contains(v)), "{t:?}");
        assert!(t.iter().any(|v| (v - 11.5).abs() > 0.01), "正弦应让柱子有起伏：{t:?}");
    }

    #[test]
    fn auto_hide_fades_over_200ms_with_bars_dimming_first() {
        let mut m = PillModel::new();
        m.show(PillState::Ok, 600, 50.0);
        let tk = m.tick(50.59);
        assert!(!tk.hide_now && !m.fading());
        assert!((m.alpha() - 0.70).abs() < 1e-9);
        let tk = m.tick(50.61);
        assert!(m.fading() && !tk.hide_now);
        assert!((m.alpha() - 0.70).abs() < 0.01);
        let _ = m.tick(50.71);
        assert!((m.alpha() - 0.35).abs() < 0.02, "alpha={}", m.alpha());
        assert!(m.bar_alpha() < 0.15, "bar_alpha={}", m.bar_alpha());
        let tk = m.tick(50.82);
        assert!(tk.hide_now);
        assert!(!m.visible());
        assert_eq!(m.state(), PillState::Hidden);
    }

    #[test]
    fn hide_starts_fade_and_is_idempotent() {
        let mut m = PillModel::new();
        m.hide(0.0);
        assert!(!m.visible());
        m.show(PillState::Recording, 0, 1.0);
        assert!(!m.fading() && m.visible());
        m.hide(1.5);
        assert!(m.fading() && m.visible());
        m.hide(1.55);
        assert!(m.fading());
        let tk = m.tick(1.76);
        assert!(tk.hide_now);
        assert!(!m.visible());
    }

    fn at(px: &[u8], x: usize, y: usize) -> [u8; 4] {
        let o = (y * WIDTH as usize + x) * 4;
        [px[o], px[o + 1], px[o + 2], px[o + 3]]
    }

    #[test]
    fn render_matches_legacy_dark_bar_palette_and_shape() {
        let px = render_bgra(1.0, &[BAR_IDLE; BARS]);
        assert_eq!(px.len(), (WIDTH * HEIGHT * 4) as usize);
        // 圆角外 → 色键 #010203（BGRA）。
        assert_eq!(at(&px, 0, 0), [0x03, 0x02, 0x01, 0]);
        // 柱外、胶囊内 → 底色 #26282a。
        assert_eq!(at(&px, 20, 23), [0x2a, 0x28, 0x26, 0]);
        // 柱端之上 → 底色。
        assert_eq!(at(&px, 67, 6), [0x2a, 0x28, 0x26, 0]);
        // 五根柱中心 x=55/61/67/73/79，正中处为白条 #f4f4f6。
        for cx in [55usize, 61, 67, 73, 79] {
            assert_eq!(at(&px, cx, 23), [0xf6, 0xf4, 0xf4, 0], "cx={cx}");
        }
        // 两条柱之间（x=58）是底色。
        assert_eq!(at(&px, 58, 23), [0x2a, 0x28, 0x26, 0]);
        // 记录态静止柱：y=20 仍在线段内。
        assert_eq!(at(&px, 67, 20), [0xf6, 0xf4, 0xf4, 0]);
        // bar_alpha 0.5 → 白条与底色各半。
        let half = render_bgra(0.5, &[BAR_IDLE; BARS]);
        assert_eq!(at(&half, 67, 23), [0x90, 0x8e, 0x8d, 0]);
        // bar_alpha 0 → 柱区也是底色。
        let none = render_bgra(0.0, &[BAR_IDLE; BARS]);
        assert_eq!(at(&none, 67, 23), [0x2a, 0x28, 0x26, 0]);
    }

    #[test]
    fn zero_height_bars_collapse_to_five_dots() {
        let dots = render_bgra(1.0, &[0.0; BARS]);
        assert_eq!(at(&dots, 67, 23), [0xf6, 0xf4, 0xf4, 0]);
        // 圆点半径 1.95、中心 (67,23)：顶缘在 y≈21.05。
        // y=20 整行在点外 → 底色；y=21 被点顶缘部分覆盖 → 介于底色与白条之间的抗锯齿灰。
        assert_eq!(at(&dots, 67, 20), [0x2a, 0x28, 0x26, 0]);
        assert_eq!(at(&dots, 67, 19), [0x2a, 0x28, 0x26, 0]);
        let edge = at(&dots, 67, 21);
        assert!(edge[0] > 0x2a && edge[0] < 0xf4, "圆点顶缘应半覆盖：{edge:?}");
        // 同样的位置在静止柱下是白的。
        let bars = render_bgra(1.0, &[BAR_IDLE; BARS]);
        assert_eq!(at(&bars, 67, 20), [0xf6, 0xf4, 0xf4, 0]);
        // 五个圆点都在。
        for cx in [55usize, 61, 67, 73, 79] {
            assert_eq!(at(&dots, cx, 23), [0xf6, 0xf4, 0xf4, 0], "cx={cx}");
        }
    }

    fn bmp_ref(name: &str) -> Vec<u8> {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(name),
        )
        .unwrap_or_else(|e| panic!("缺少参考帧 {name}: {e}"));
        assert_eq!(&bytes[..2], b"BM", "{name} 不是 BMP");
        let data_off = u32::from_le_bytes(bytes[10..14].try_into().unwrap()) as usize;
        let w = i32::from_le_bytes(bytes[18..22].try_into().unwrap());
        let h = i32::from_le_bytes(bytes[22..26].try_into().unwrap());
        let bpp = u16::from_le_bytes(bytes[28..30].try_into().unwrap());
        assert_eq!((w, h, bpp), (WIDTH, HEIGHT, 32), "{name} 头字段");
        let stride = w as usize * 4;
        let mut top_down = Vec::with_capacity(stride * h as usize);
        for y in (0..h as usize).rev() {
            let row = data_off + y * stride;
            top_down.extend_from_slice(&bytes[row..row + stride]);
        }
        top_down
    }

    fn max_channel_delta(actual: &[u8], expected: &[u8]) -> u8 {
        assert_eq!(actual.len(), expected.len());
        let mut worst = 0u8;
        for (a, b) in actual.chunks_exact(4).zip(expected.chunks_exact(4)) {
            // alpha 字节单独要求一致，不进入容差。
            assert_eq!(a[3], 0, "BGRA alpha 字节必须为 0");
            assert_eq!(b[3], 0);
            for ch in 0..3 {
                worst = worst.max(a[ch].abs_diff(b[ch]));
            }
        }
        worst
    }

    // 容差 2/255：只吸收不同 CPU/图形库一两个灰阶的舍入差，不吸收形状偏移。
    // 参考图由本实现用固定输入生成；重新生成命令见 examples/dump_frames.rs。
    const REF_TOLERANCE: u8 = 2;

    #[test]
    fn idle_bars_reference_frame_matches_key_regions_with_tolerance() {
        let actual = render_bgra(1.0, &[BAR_IDLE; BARS]);
        let ref_px = bmp_ref("idle_bars.bmp");
        let worst = max_channel_delta(&actual, &ref_px);
        assert!(worst <= REF_TOLERANCE, "idle 参考帧最大通道差 {worst} 超过 {REF_TOLERANCE}");
        // 关键区域固定断言（不依赖参考图）：五根柱中心亮、间隙与圆角外是底色/色键。
        for cx in [55usize, 61, 67, 73, 79] {
            assert_eq!(at(&actual, cx, 23), [0xf6, 0xf4, 0xf4, 0]);
        }
        assert_eq!(at(&actual, 58, 23), [0x2a, 0x28, 0x26, 0]);
        assert_eq!(at(&actual, 0, 0), [0x03, 0x02, 0x01, 0]);
        assert_eq!(at(&actual, 67, 6), [0x2a, 0x28, 0x26, 0]);
    }

    #[test]
    fn recording_dot_and_wave_reference_frames_match_with_tolerance() {
        let dots = render_bgra(1.0, &[0.0; BARS]);
        let dots_ref = bmp_ref("recording_dots.bmp");
        let worst_dots = max_channel_delta(&dots, &dots_ref);
        assert!(worst_dots <= REF_TOLERANCE, "dots 参考帧最大通道差 {worst_dots}");
        for cx in [55usize, 61, 67, 73, 79] {
            assert_eq!(at(&dots, cx, 23), [0xf6, 0xf4, 0xf4, 0]);
        }
        assert_eq!(at(&dots, 67, 20), [0x2a, 0x28, 0x26, 0], "圆点上方应是底色");

        let wave = render_bgra(1.0, &[4.0, 9.5, 14.25, 8.75, 5.5]);
        let wave_ref = bmp_ref("recording_wave.bmp");
        let worst_wave = max_channel_delta(&wave, &wave_ref);
        assert!(worst_wave <= REF_TOLERANCE, "wave 参考帧最大通道差 {worst_wave}");
        // 中间柱最高（半高 14.25，顶端 y≈8.75）：y=9 在中间柱是白色，两侧更矮到不了。
        assert_eq!(at(&wave, 67, 9), [0xf6, 0xf4, 0xf4, 0], "中间柱应到 y=9");
        assert_eq!(at(&wave, 55, 9), [0x2a, 0x28, 0x26, 0], "左柱不应到 y=9");
        assert_eq!(at(&wave, 79, 9), [0x2a, 0x28, 0x26, 0], "右柱不应到 y=9");
        // y=8 在圆帽抗锯齿边缘：介于底色和白色之间，不是硬切。
        let cap = at(&wave, 67, 8);
        assert!(cap[0] > 0x2a && cap[0] < 0xf4, "圆帽边缘应为过渡灰: {cap:?}");
    }

    #[test]
    fn window_alpha_mapping_matches_legacy_and_bars_dim_before_body() {
        // 整窗 0.70 由分层窗口负责；渲染器输出的是不透明直色，alpha 字节恒 0。
        let full = render_bgra(1.0, &[BAR_IDLE; BARS]);
        assert_eq!(max_channel_delta(&full, &full), 0);
        assert_eq!(at(&full, 67, 23), [0xf6, 0xf4, 0xf4, 0], "整窗 70% 不预乘");
        // 白条随 bar_alpha 从 1→0.5→0 单调变暗，胶囊底色与色键保持不变。
        let dim = render_bgra(0.25, &[BAR_IDLE; BARS]);
        let mid = render_bgra(0.5, &[BAR_IDLE; BARS]);
        let off = render_bgra(0.0, &[BAR_IDLE; BARS]);
        let lum = |px: &[u8]| u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2]);
        let (l1, l2, l3) = (lum(&at(&full, 67, 23)), lum(&at(&mid, 67, 23)), lum(&at(&off, 67, 23)));
        assert!(l1 > l2 && l2 > l3, "{l1} {l2} {l3}");
        // 0.25 白条与底色混合：B 42*0.75+244*0.25=92.5→93, G→91, R 38*0.75+246*0.25=90。
        assert_eq!(at(&dim, 67, 23), [93, 91, 90, 0]);
        for px in [&dim, &mid, &off] {
            assert_eq!(at(px, 20, 23), [0x2a, 0x28, 0x26, 0], "底色不随白条变暗");
            assert_eq!(at(px, 0, 0), [0x03, 0x02, 0x01, 0], "色键不随白条变暗");
            assert_eq!(px.len(), (WIDTH * HEIGHT * 4) as usize);
        }
        // 透明渐变本身由模型负责：整窗 alpha 从 0.70 线性降到 0，白条前 110ms 先暗掉。
        assert!((WINDOW_ALPHA - 0.70).abs() < 1e-12);
        assert_eq!((FADE_MS, BAR_FADE_MS), (200, 110));
    }
}
