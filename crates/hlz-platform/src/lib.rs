//! Windows 平台层：热键解析与监听、Unicode 注入、剪贴板保护、音频采集。
//! 纯函数（解析、编码、分类）不依赖窗口句柄；Win32 调用集中在 `win` 模块。

use hlz_types::ErrorCode;

/// Win32 `RegisterHotKey` 的修饰键位。
pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;
/// 按住热键时不重复产生 WM_HOTKEY（Windows 7+）。
pub const MOD_NOREPEAT: u32 = 0x4000;

/// 一次热键边沿：按下或松开（松开仅在 hold 模式由轮询得到）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerEdge {
    Down,
    Up,
}

/// 解析后的热键：同时给出注册用的键码和按住检测用的规范化修饰键。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedHotkey {
    pub modifiers: u32,
    pub vk: u16,
    pub modifier_keys: Vec<String>,
    pub key: String,
}

/// 规范化 `"Ctrl + Shift + f9"` / `"rctrl"` 等写法：修饰键合并为 ctrl/shift/alt/win，主键小写。
#[must_use]
pub fn normalize_hotkey(raw: &str) -> String {
    let raw_parts: Vec<&str> = raw.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
    if raw_parts.len() == 1 {
        let single = raw_parts[0].to_ascii_lowercase();
        if matches!(single.as_str(), "lctrl" | "rctrl" | "lshift" | "rshift" | "lalt" | "ralt") {
            return single;
        }
    }
    let mut mods: Vec<String> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for part in raw.split('+').map(|p| p.trim()).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "lctrl" | "rctrl" => push_unique(&mut mods, "ctrl".to_string()),
            "shift" | "lshift" | "rshift" => push_unique(&mut mods, "shift".to_string()),
            "alt" | "lalt" | "ralt" => push_unique(&mut mods, "alt".to_string()),
            "win" | "lwin" | "rwin" => push_unique(&mut mods, "win".to_string()),
            other => keys.push(other.to_string()),
        }
    }
    mods.extend(keys);
    mods.join("+")
}

fn push_unique<T: PartialEq>(vec: &mut Vec<T>, value: T) {
    if !vec.contains(&value) {
        vec.push(value);
    }
}

/// 规范化 Windows 虚拟键码（字母数字、F1–F24、修饰键、方向键与常用符号键）。
#[must_use]
pub fn vk_from_name(name: &str) -> Option<u16> {
    let n = name.trim().to_ascii_lowercase();
    if n.len() == 1 && n.is_ascii() {
        let c = n.as_bytes()[0];
        if c.is_ascii_alphabetic() {
            return Some(c.to_ascii_uppercase() as u16);
        }
        if c.is_ascii_digit() {
            return Some(c as u16);
        }
    }
    if let Some(num) = n.strip_prefix('f').and_then(|s| s.parse::<u16>().ok()) {
        if (1..=24).contains(&num) {
            return Some(0x70 + num - 1);
        }
    }
    Some(match n.as_str() {
        "backspace" => 0x08,
        "tab" => 0x09,
        "enter" | "return" => 0x0D,
        "shift" => 0x10,
        "ctrl" | "control" => 0x11,
        "alt" => 0x12,
        "capslock" => 0x14,
        "esc" | "escape" => 0x1B,
        "space" => 0x20,
        "pageup" | "prior" => 0x21,
        "pagedown" | "next" => 0x22,
        "end" => 0x23,
        "home" => 0x24,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "insert" => 0x2D,
        "delete" | "del" => 0x2E,
        "win" | "lwin" => 0x5B,
        "rwin" => 0x5C,
        "lshift" => 0xA0,
        "rshift" => 0xA1,
        "lctrl" => 0xA2,
        "rctrl" => 0xA3,
        "lalt" => 0xA4,
        "ralt" => 0xA5,
        "semicolon" => 0xBA,
        "equals" => 0xBB,
        "comma" => 0xBC,
        "minus" => 0xBD,
        "period" => 0xBE,
        "slash" => 0xBF,
        "backquote" => 0xC0,
        "bracketleft" => 0xDB,
        "backslash" => 0xDC,
        "bracketright" => 0xDD,
        "quote" => 0xDE,
        _ => return None,
    })
}

/// 把热键字符串解析成 `(modifiers bitmask, vk, 修饰键名, 主键名)`；必须恰好一个非修饰主键。
pub fn parse_hotkey(raw: &str) -> Result<ParsedHotkey, String> {
    let normalized = normalize_hotkey(raw);
    if normalized.is_empty() {
        return Err("热键为空".to_string());
    }
    // 单侧修饰键可单独录入；解析出的 modifiers 保持为 0，监听器改走实体键盘轮询。
    if matches!(normalized.as_str(), "lctrl" | "rctrl" | "lshift" | "rshift" | "lalt" | "ralt") {
        let vk = vk_from_name(&normalized).ok_or_else(|| format!("无法识别的独立修饰键: {raw}"))?;
        return Ok(ParsedHotkey { modifiers: 0, vk, modifier_keys: Vec::new(), key: normalized });
    }
    let mut modifiers = 0u32;
    let mut modifier_keys: Vec<String> = Vec::new();
    let mut key: Option<String> = None;
    let mut vk: Option<u16> = None;
    for part in normalized.split('+').filter(|p| !p.is_empty()) {
        let bit = match part {
            "ctrl" => Some(MOD_CONTROL),
            "shift" => Some(MOD_SHIFT),
            "alt" => Some(MOD_ALT),
            "win" => Some(MOD_WIN),
            _ => None,
        };
        if let Some(bit) = bit {
            modifiers |= bit;
            push_unique(&mut modifier_keys, part.to_string());
            continue;
        }
        if key.is_some() {
            return Err(format!("热键包含多个主键: {raw}"));
        }
        let code = vk_from_name(part).ok_or_else(|| format!("无法识别的热键主键 `{part}`"))?;
        key = Some(part.to_string());
        vk = Some(code);
    }
    let (Some(key), Some(vk)) = (key, vk) else {
        return Err(format!("热键缺少主键（如 F9 / a）: {raw}"));
    };
    Ok(ParsedHotkey { modifiers, vk, modifier_keys, key })
}

/// Unicode 注入事件：`scan` 存 UTF-16 码元，`flags` 预留（0 = keydown）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnicodeKeyEvent {
    pub scan: u16,
    pub flags: u32,
}

/// 每个 UTF-16 码元一条事件，供上层或测试检查字符编码；实际注入见 `win::type_unicode`。
#[must_use]
pub fn unicode_key_events(text: &str) -> Vec<UnicodeKeyEvent> {
    text.encode_utf16().map(|unit| UnicodeKeyEvent { scan: unit, flags: 0 }).collect()
}

/// 引擎/录音错误 -> 统一错误码。
#[must_use]
pub fn classify_engine_failure(err: &str) -> ErrorCode {
    if err.contains("unreachable") {
        ErrorCode::EngineUnreachable
    } else if err.contains("HTTP") {
        ErrorCode::EngineHttpError
    } else {
        ErrorCode::EngineBadResponse
    }
}

/// 按注入方式把文本送到前台程序：`type` 用 Unicode SendInput，`clipboard` 用剪贴板 + Ctrl+V，
/// `print` 只打印到标准输出（便于隔离测试）。
pub fn inject_text(mode: &str, text: &str) -> Result<(), String> {
    #[cfg(windows)]
    let target = if mode == "clipboard" || mode == "type" {
        Some(win::foreground_window())
    } else {
        None
    };
    #[cfg(not(windows))]
    let target: Option<isize> = None;
    inject_text_bound(mode, text, target)
}

/// 将文本投递到绑定的前台窗口句柄。`None` 表示不绑定（仅 `print` 或测试替身）。
pub fn inject_text_bound(mode: &str, text: &str, target: Option<isize>) -> Result<(), String> {
    if text.is_empty() {
        return Ok(());
    }
    match mode {
        "print" => {
            println!("{text}");
            Ok(())
        }
        "type" => {
            #[cfg(windows)]
            {
                let target = target.ok_or_else(|| "目标窗口未知，已停止自动输出".to_string())?;
                if win::type_unicode_to(target, text) {
                    Ok(())
                } else {
                    Err(format!(
                        "SendInput 注入失败或目标窗口已切换 (Win32 error {})",
                        win::last_error()
                    ))
                }
            }
            #[cfg(not(windows))]
            {
                let _ = (text, target);
                Err("type 注入仅在 Windows 可用".to_string())
            }
        }
        "clipboard" => {
            #[cfg(windows)]
            {
                let target = target.ok_or_else(|| "目标窗口未知，已停止自动输出".to_string())?;
                win::inject_via_clipboard_to(target, text)
            }
            #[cfg(not(windows))]
            {
                let _ = (text, target);
                Err("clipboard 注入仅在 Windows 可用".to_string())
            }
        }
        other => Err(format!("未知注入方式: {other}")),
    }
}

/// 写入剪贴板后等到目标窗口可读取的间隔（毫秒）。
pub const CLIPBOARD_PASTE_SETTLE_MS: u64 = 60;
/// 发送 Ctrl+V 后留给目标程序读取、随后再恢复旧文本的延迟（毫秒）。
pub const CLIPBOARD_RESTORE_DELAY_MS: u64 = 800;

/// 剪贴板注入的副作用接口：真实实现走 Win32，测试实现记录调用顺序并模拟失败。
pub trait ClipboardIo {
    fn read_text(&mut self) -> Option<String>;
    fn write_text(&mut self, text: &str) -> bool;
    fn send_paste(&mut self) -> bool;
    fn type_unicode(&mut self, text: &str) -> bool;
    fn wait_ms(&mut self, ms: u64);
    /// 剪贴板当前是否只含可安全替换的纯文本（默认兼容测试替身）。
    fn can_replace(&mut self) -> bool {
        true
    }
    /// 平台剪贴板序号：写入后记录，粘贴前/恢复前确认期间无人改写。
    fn clipboard_seq(&mut self) -> Option<u32> {
        None
    }
    /// 绑定的目标窗口是否仍在前台；默认兼容测试替身。
    fn target_ok(&mut self) -> bool {
        true
    }
}

fn restore_text<C: ClipboardIo + ?Sized>(io: &mut C, backup: &Option<String>) {
    if let Some(old) = backup {
        let _ = io.write_text(old);
    }
}

fn fallback_type<C: ClipboardIo + ?Sized>(io: &mut C, text: &str, cause: &str) -> Result<(), String> {
    if io.type_unicode(text) {
        Ok(())
    } else {
        Err(format!("{cause}；Unicode 按键回退也失败"))
    }
}

/// 剪贴板注入核心流程：确认可替换且目标仍在 → 写新文本 → 读回核对 → 等待 → 复核内容与
/// 剪贴板序号 → Ctrl+V → 延迟 → 只在仍归本次所有时恢复旧文本。
///
/// 粘贴前发现外部修改或目标变化：不粘贴、不覆盖外部内容，直接报错。
/// 仅在尚未派发粘贴时允许 Unicode 回退；一旦派发了粘贴事件，不再自动重放。
pub fn inject_via_clipboard_with<C: ClipboardIo + ?Sized>(io: &mut C, text: &str) -> Result<(), String> {
    if text.is_empty() {
        return Ok(());
    }
    if !io.can_replace() {
        return fallback_type(io, text, "剪贴板含非纯文本内容，保留原内容");
    }
    let backup = io.read_text();
    if !io.write_text(text) {
        restore_text(io, &backup);
        return fallback_type(io, text, "写入剪贴板失败");
    }
    let owned_seq = io.clipboard_seq();
    if io.read_text().as_deref() != Some(text) {
        restore_text(io, &backup);
        return fallback_type(io, text, "剪贴板读回校验失败");
    }
    io.wait_ms(CLIPBOARD_PASTE_SETTLE_MS);
    if let (Some(expected), Some(now)) = (owned_seq, io.clipboard_seq()) {
        if expected != now {
            return Err("剪贴板在粘贴前被其他程序修改，已停止自动输出".to_string());
        }
    }
    if io.read_text().as_deref() != Some(text) {
        return Err("剪贴板在粘贴前被其他程序修改，已停止自动输出".to_string());
    }
    if !io.target_ok() {
        if owned_still_ours(io, owned_seq, text) {
            restore_text(io, &backup);
        }
        return Err("目标窗口已切换，已停止自动输出".to_string());
    }
    if !io.send_paste() {
        if owned_still_ours(io, owned_seq, text) {
            restore_text(io, &backup);
        }
        return fallback_type(io, text, "SendInput Ctrl+V 失败");
    }
    if let Some(old) = &backup {
        io.wait_ms(CLIPBOARD_RESTORE_DELAY_MS);
        if owned_still_ours(io, owned_seq, text) {
            let _ = io.write_text(old);
        }
    }
    Ok(())
}

fn owned_still_ours<C: ClipboardIo + ?Sized>(io: &mut C, owned_seq: Option<u32>, text: &str) -> bool {
    if let (Some(expected), Some(now)) = (owned_seq, io.clipboard_seq()) {
        if expected != now {
            return false;
        }
    }
    io.read_text().as_deref() == Some(text)
}

#[cfg(windows)]
pub mod audio;
#[cfg(windows)]
pub mod desktop;
#[cfg(windows)]
pub mod gpu;
#[cfg(windows)]
pub mod win {
    //! 这里所有函数都是对 Win32 API 的直接封装；没有全局状态，线程安全由调用方保证。

    use super::{ParsedHotkey, TriggerEdge};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::Arc;
    use std::time::Duration;

    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(hwnd: isize) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, mem: isize) -> isize;
        fn GetClipboardData(format: u32) -> isize;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn SendInput(count: u32, inputs: *const Input, size: i32) -> u32;
        fn RegisterHotKey(hwnd: isize, id: i32, modifiers: u32, vk: u32) -> i32;
        fn UnregisterHotKey(hwnd: isize, id: i32) -> i32;
        fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn PeekMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32, remove: u32) -> i32;
        fn PostThreadMessageW(thread_id: u32, msg: u32, wparam: usize, lparam: isize) -> i32;
        fn GetAsyncKeyState(vk: i32) -> i16;
        fn GetForegroundWindow() -> isize;
        fn GetClipboardSequenceNumber() -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> isize;
        fn GlobalLock(hmem: isize) -> *mut u8;
        fn GlobalUnlock(hmem: isize) -> i32;
        fn GlobalFree(hmem: isize) -> isize;
        fn CreateMutexW(attrs: *const u8, initial_owner: i32, name: *const u16) -> isize;
        fn CloseHandle(handle: isize) -> i32;
        fn GetLastError() -> u32;
        fn GetCurrentThreadId() -> u32;
    }

    pub const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;
    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_KEYUP: u32 = 0x0002;
    const KEYEVENTF_UNICODE: u32 = 0x0004;
    const ERROR_ALREADY_EXISTS: u32 = 183;
    const ERROR_HOTKEY_ALREADY_REGISTERED: u32 = 1409;
    const WM_HOTKEY: u32 = 0x0312;
    const WM_QUIT: u32 = 0x0012;
    const PM_REMOVE: u32 = 0x0001;
    const PM_NOREMOVE: u32 = 0x0000;
    const HOTKEY_ID: i32 = 0x484C;
    const VK_CONTROL: i32 = 0x11;
    const VK_SHIFT: i32 = 0x10;
    const VK_MENU: i32 = 0x12;
    const VK_LWIN: i32 = 0x5B;
    const VK_RWIN: i32 = 0x5C;
    const VK_ESCAPE: i32 = 0x1B;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeybdInput {
        vk: u16,
        scan: u16,
        flags: u32,
        time: u32,
        extra: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MouseInput {
        dx: i32,
        dy: i32,
        mouse_data: u32,
        flags: u32,
        time: u32,
        extra: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    union InputUnion {
        key: KeybdInput,
        mouse: MouseInput,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Input {
        kind: u32,
        union_: InputUnion,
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

    /// 最近一次 Win32 错误码。
    pub fn last_error() -> u32 {
        unsafe { GetLastError() }
    }

    /// 单实例锁：持有命名互斥量句柄期间独占；`Drop` 关闭句柄，进程异常退出时由系统回收。
    pub struct InstanceLock {
        handle: isize,
    }

    impl InstanceLock {
        /// 获取独占锁。已有实例持有同名互斥量时返回 Err；创建失败也返回 Err（不再放行）。
        pub fn acquire(name: &str) -> Result<Self, String> {
            let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: 标准 Win32 调用，name 是以 NUL 结尾的 UTF-16 缓冲。
            let handle = unsafe { CreateMutexW(std::ptr::null(), 0, wide.as_ptr()) };
            if handle == 0 {
                return Err(format!("创建单实例互斥量失败 (Win32 error {})", last_error()));
            }
            let already = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            if already {
                unsafe {
                    CloseHandle(handle);
                }
                return Err(format!("已有实例在运行（{name}）"));
            }
            Ok(Self { handle })
        }
    }

    impl Drop for InstanceLock {
        fn drop(&mut self) {
            if self.handle != 0 {
                unsafe {
                    CloseHandle(self.handle);
                }
                self.handle = 0;
            }
        }
    }

    /// 兼容旧入口：返回 true 表示拿到了独占锁（句柄故意保持到进程退出）。
    /// 新代码应直接持有 [`InstanceLock`]，以便按退出顺序释放。
    pub fn acquire_single_instance(name: &str) -> bool {
        match InstanceLock::acquire(name) {
            Ok(lock) => {
                std::mem::forget(lock);
                true
            }
            Err(_) => false,
        }
    }

    /// 取消键（Esc）当前是否按下：仅在听写进行中对未提交轮次采样。
    pub fn escape_down() -> bool {
        (unsafe { GetAsyncKeyState(VK_ESCAPE) } as u16 & 0x8000) != 0
    }

    /// 控制台 Ctrl+C / Ctrl+Break / 关窗标记：置位后由主循环按退出顺序收尾。
    static CTRL_C_FLAG: AtomicBool = AtomicBool::new(false);

    unsafe extern "system" fn ctrl_c_handler(ctrl_type: u32) -> i32 {
        if ctrl_type <= 2 {
            CTRL_C_FLAG.store(true, Ordering::SeqCst);
            1
        } else {
            0
        }
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<unsafe extern "system" fn(u32) -> i32>, add: i32) -> i32;
    }

    /// 安装 Ctrl+C/Ctrl+Break 处理器：不直接退出进程，让主循环走正常收尾。
    pub fn install_ctrl_c_handler() {
        CTRL_C_FLAG.store(false, Ordering::SeqCst);
        unsafe {
            SetConsoleCtrlHandler(Some(ctrl_c_handler), 1);
        }
    }

    /// Ctrl+C 是否已触发。
    pub fn ctrl_c_pressed() -> bool {
        CTRL_C_FLAG.load(Ordering::SeqCst)
    }

    /// 写入纯文本到剪贴板（CF_UNICODETEXT）。
    pub fn set_clipboard_text(text: &str) -> bool {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * 2;
        unsafe {
            if OpenClipboard(0) == 0 {
                return false;
            }
            let ok = (|| {
                if EmptyClipboard() == 0 {
                    return false;
                }
                let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
                if mem == 0 {
                    return false;
                }
                let ptr = GlobalLock(mem) as *mut u16;
                if ptr.is_null() {
                    GlobalFree(mem);
                    return false;
                }
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                if GlobalUnlock(mem) == 0 && last_error() != 0 {
                    // GlobalUnlock 返回 0 且 GetLastError==0 仍表示成功；仅在分配失败时放弃。
                }
                if SetClipboardData(CF_UNICODETEXT, mem) == 0 {
                    GlobalFree(mem);
                    return false;
                }
                true
            })();
            CloseClipboard();
            ok
        }
    }

    /// 读取剪贴板中的纯文本；剪贴板锁住或没有文本返回 None。
    pub fn clipboard_text() -> Option<String> {
        clipboard_text_limited(4 * 1024 * 1024)
    }

    /// 读取纯文本，扫描最多 `max_utf16_units` 个码元；找不到终止 NUL 视为不可安全备份。
    pub fn clipboard_text_limited(max_utf16_units: usize) -> Option<String> {
        unsafe {
            if OpenClipboard(0) == 0 {
                return None;
            }
            let out = clipboard_text_locked(max_utf16_units);
            CloseClipboard();
            out
        }
    }

    /// 调用方已经持有剪贴板锁时读取文本；不再嵌套 OpenClipboard。
    unsafe fn clipboard_text_locked(max_utf16_units: usize) -> Option<String> {
        if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
            return None;
        }
        let h = GetClipboardData(CF_UNICODETEXT);
        if h == 0 {
            return None;
        }
        let ptr = GlobalLock(h) as *const u16;
        if ptr.is_null() {
            return None;
        }
        let mut len = 0usize;
        while len < max_utf16_units && *ptr.add(len) != 0 {
            len += 1;
        }
        let out = if len < max_utf16_units && *ptr.add(len) == 0 {
            let slice = std::slice::from_raw_parts(ptr, len);
            Some(String::from_utf16_lossy(slice))
        } else {
            None
        };
        GlobalUnlock(h);
        out
    }

    /// 剪贴板是否只含纯文本（没有图片、文件列表或富文本等会丢失的格式）。
    pub fn clipboard_is_plain_text_replaceable() -> bool {
        const CF_BITMAP: u32 = 2;
        const CF_METAFILEPICT: u32 = 3;
        const CF_DIB: u32 = 8;
        const CF_PALETTE: u32 = 9;
        const CF_HDROP: u32 = 15;
        const CF_LOCALE: u32 = 16;
        const CF_DIBV5: u32 = 17;
        unsafe {
            if OpenClipboard(0) == 0 {
                return false;
            }
            let formats = [
                CF_BITMAP,
                CF_METAFILEPICT,
                CF_DIB,
                CF_PALETTE,
                CF_HDROP,
                CF_DIBV5,
                CF_LOCALE,
                register_clipboard_format("Rich Text Format"),
                register_clipboard_format("HTML Format"),
            ];
            let has_other = formats
                .iter()
                .filter(|&&f| f != 0)
                .any(|&f| IsClipboardFormatAvailable(f) != 0);
            let has_text = IsClipboardFormatAvailable(CF_UNICODETEXT) != 0;
            let text_readable = !has_text || clipboard_text_locked(4 * 1024 * 1024).is_some();
            CloseClipboard();
            !has_other && text_readable
        }
    }

    fn register_clipboard_format(name: &str) -> u32 {
        #[link(name = "user32")]
        extern "system" {
            fn RegisterClipboardFormatW(name: *const u16) -> u32;
        }
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { RegisterClipboardFormatW(wide.as_ptr()) }
    }

    fn push_unicode_event(inputs: &mut Vec<Input>, unit: u16, flags: u32) {
        inputs.push(Input { kind: INPUT_KEYBOARD, union_: InputUnion { key: KeybdInput { vk: 0, scan: unit, flags, time: 0, extra: 0 } } });
    }

    /// 用 SendInput + KEYEVENTF_UNICODE 注入文本；按 256 个 UTF-16 码元分块（不拆代理对）。
    /// 不触碰剪贴板。全部派发成功返回 true。
    pub fn type_unicode(text: &str) -> bool {
        type_unicode_to(foreground_window(), text)
    }

    /// 绑定目标窗口的 Unicode 注入：每个 256 码元块前后复核前台窗口。
    pub fn type_unicode_to(target: isize, text: &str) -> bool {
        if text.is_empty() {
            return true;
        }
        if target == 0 {
            return false;
        }
        for chunk in hlz_text::utf16_chunks(text, 256) {
            if foreground_window() != target {
                return false;
            }
            let mut inputs = Vec::with_capacity(chunk.len() * 2);
            for unit in chunk {
                push_unicode_event(&mut inputs, unit, KEYEVENTF_UNICODE);
                push_unicode_event(&mut inputs, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
            }
            let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<Input>() as i32) };
            if sent as usize != inputs.len() {
                return false;
            }
            if foreground_window() != target {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        true
    }

    /// 向前台窗口发送 Ctrl+V。
    pub fn send_ctrl_v() -> bool {
        let mut inputs = Vec::with_capacity(4);
        let key = |vk: u16, flags: u32| Input { kind: INPUT_KEYBOARD, union_: InputUnion { key: KeybdInput { vk, scan: 0, flags, time: 0, extra: 0 } } };
        inputs.push(key(0x11, 0));
        inputs.push(key(0x56, 0));
        inputs.push(key(0x56, KEYEVENTF_KEYUP));
        inputs.push(key(0x11, KEYEVENTF_KEYUP));
        let sent = unsafe { SendInput(4, inputs.as_ptr(), std::mem::size_of::<Input>() as i32) };
        sent == 4
    }

    /// 系统剪贴板 + SendInput 后端；注入流程与回退见 [`super::inject_via_clipboard_with`]。
    pub struct SystemClipboard {
        target: isize,
    }

    impl SystemClipboard {
        pub fn new(target: isize) -> Self {
            Self { target }
        }
    }

    impl super::ClipboardIo for SystemClipboard {
        fn read_text(&mut self) -> Option<String> {
            clipboard_text()
        }

        fn write_text(&mut self, text: &str) -> bool {
            set_clipboard_text(text)
        }

        fn send_paste(&mut self) -> bool {
            send_ctrl_v()
        }

        fn type_unicode(&mut self, text: &str) -> bool {
            type_unicode_to(self.target, text)
        }

        fn wait_ms(&mut self, ms: u64) {
            std::thread::sleep(Duration::from_millis(ms));
        }

        fn can_replace(&mut self) -> bool {
            clipboard_is_plain_text_replaceable()
        }

        fn clipboard_seq(&mut self) -> Option<u32> {
            Some(unsafe { GetClipboardSequenceNumber() })
        }

        fn target_ok(&mut self) -> bool {
            self.target != 0 && foreground_window() == self.target
        }
    }

    /// 剪贴板注入入口：真实系统剪贴板 + Ctrl+V，失败时恢复旧文本并尝试 Unicode 回退。
    pub fn inject_via_clipboard(text: &str) -> Result<(), String> {
        inject_via_clipboard_to(foreground_window(), text)
    }

    /// 绑定调用方记录的目标窗口；切窗后不粘贴、不自动切回。
    pub fn inject_via_clipboard_to(target: isize, text: &str) -> Result<(), String> {
        let mut io = SystemClipboard::new(target);
        super::inject_via_clipboard_with(&mut io, text)
    }

    /// 当前前台窗口句柄（排错时打印，不做安全判定）。
    pub fn foreground_window() -> isize {
        unsafe { GetForegroundWindow() }
    }

    /// 当前前台窗口所属进程的映像名（设置界面避开自己的窗口，防热键被界面吃掉）。
    pub fn foreground_process_name() -> Option<String> {
        #[link(name = "user32")]
        extern "system" {
            fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
            fn QueryFullProcessImageNameW(handle: isize, flags: u32, buf: *mut u16, size: *mut u32) -> i32;
        }
        let hwnd = foreground_window();
        if hwnd == 0 {
            return None;
        }
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        if pid == 0 {
            return None;
        }
        // PROCESS_QUERY_LIMITED_INFORMATION
        let handle = unsafe { OpenProcess(0x1000, 0, pid) };
        if handle == 0 {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) };
        unsafe {
            CloseHandle(handle);
        }
        if ok == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        full.rsplit(['\\', '/']).next().map(str::to_string)
    }

    /// 取本进程可执行文件完整路径（UTF-16 调用 GetModuleFileNameW）。
    pub fn current_exe_path() -> Option<std::path::PathBuf> {
        std::env::current_exe().ok()
    }

    // ───────────── 开机自启动：HKCU\Software\Microsoft\Windows\CurrentVersion\Run ─────────────

    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    /// 旧版 Python 客户端的注册表值名，只读判断，不修改。
    pub const LEGACY_AUTOSTART_VALUE: &str = "话痨熊";
    /// Rust 设置界面的自启动值名。
    pub const AUTOSTART_VALUE: &str = "HlzCoreSettings";

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(key: isize, subkey: *const u16, options: u32, sam: u32, out: *mut isize) -> i32;
        fn RegCreateKeyExW(key: isize, subkey: *const u16, reserved: u32, class: *mut u16, options: u32, sam: u32, sec: *mut u8, out: *mut isize, disp: *mut u32) -> i32;
        fn RegSetValueExW(key: isize, value: *const u16, reserved: u32, ty: u32, data: *const u8, bytes: u32) -> i32;
        fn RegQueryValueExW(key: isize, value: *const u16, reserved: *mut u32, ty: *mut u32, data: *mut u8, bytes: *mut u32) -> i32;
        fn RegDeleteValueW(key: isize, value: *const u16) -> i32;
        fn RegCloseKey(key: isize) -> i32;
    }
    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    const KEY_QUERY_VALUE: u32 = 0x0001;
    const KEY_SET_VALUE: u32 = 0x0002;
    const REG_SZ: u32 = 1;
    const ERROR_FILE_NOT_FOUND: i32 = 2;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// 读取 Run 值（REG_SZ）；不存在返回 Ok(None)。
    pub fn run_value(name: &str) -> Result<Option<String>, String> {
        let key_w = wide(RUN_KEY);
        let mut hkey: isize = 0;
        let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key_w.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) };
        if rc == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if rc != 0 {
            return Err(format!("RegOpenKeyExW 失败 ({rc})"));
        }
        let name_w = wide(name);
        let mut ty = 0u32;
        let mut bytes = 0u32;
        let rc = unsafe { RegQueryValueExW(hkey, name_w.as_ptr(), std::ptr::null_mut(), &mut ty, std::ptr::null_mut(), &mut bytes) };
        if rc == ERROR_FILE_NOT_FOUND {
            unsafe {
                RegCloseKey(hkey);
            }
            return Ok(None);
        }
        if rc != 0 {
            unsafe {
                RegCloseKey(hkey);
            }
            return Err(format!("RegQueryValueExW(读长度) 失败 ({rc})"));
        }
        let mut buf = vec![0u8; (bytes as usize).max(2) + 2];
        let mut size = buf.len() as u32;
        let rc = unsafe { RegQueryValueExW(hkey, name_w.as_ptr(), std::ptr::null_mut(), &mut ty, buf.as_mut_ptr(), &mut size) };
        unsafe {
            RegCloseKey(hkey);
        }
        if rc != 0 {
            return Err(format!("RegQueryValueExW(读数据) 失败 ({rc})"));
        }
        if ty != REG_SZ {
            return Ok(None);
        }
        let units: Vec<u16> = buf[..size as usize].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
        Ok(Some(String::from_utf16_lossy(&units[..end])))
    }

    /// 写入 Run 值（REG_SZ）。只改 `name` 指定的这一个值。
    pub fn set_run_value(name: &str, command: &str) -> Result<(), String> {
        let key_w = wide(RUN_KEY);
        let mut hkey: isize = 0;
        let rc = unsafe { RegCreateKeyExW(HKEY_CURRENT_USER, key_w.as_ptr(), 0, std::ptr::null_mut(), 0, KEY_SET_VALUE, std::ptr::null_mut(), &mut hkey, std::ptr::null_mut()) };
        if rc != 0 {
            return Err(format!("RegCreateKeyExW 失败 ({rc})"));
        }
        let name_w = wide(name);
        let data = wide(command);
        let rc = unsafe { RegSetValueExW(hkey, name_w.as_ptr(), 0, REG_SZ, data.as_ptr() as *const u8, (data.len() * 2) as u32) };
        unsafe {
            RegCloseKey(hkey);
        }
        if rc != 0 {
            return Err(format!("RegSetValueExW 失败 ({rc})"));
        }
        Ok(())
    }

    /// 删除 Run 值；值不存在视为成功。
    pub fn delete_run_value(name: &str) -> Result<(), String> {
        let key_w = wide(RUN_KEY);
        let mut hkey: isize = 0;
        let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key_w.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) };
        if rc == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        if rc != 0 {
            return Err(format!("RegOpenKeyExW 失败 ({rc})"));
        }
        let name_w = wide(name);
        let rc = unsafe { RegDeleteValueW(hkey, name_w.as_ptr()) };
        unsafe {
            RegCloseKey(hkey);
        }
        if rc == 0 || rc == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(format!("RegDeleteValueW 失败 ({rc})"))
        }
    }

    /// 全局热键监听器：独立线程注册 RegisterHotKey 并阻塞在 GetMessageW。
    /// toggle 模式每次 WM_HOTKEY 发一个 `Down`；hold 模式在首次按下后轮询键位，任一键释放时发 `Up`。
    pub struct HotkeyListener {
        stop: Arc<AtomicBool>,
        thread_id: u32,
        join: Option<std::thread::JoinHandle<()>>,
        watcher: Option<crate::desktop::HeldKeyWatcher>,
    }

    impl HotkeyListener {
        pub fn start(raw_hotkey: &str, hotkey_mode: &str) -> Result<(Self, Receiver<TriggerEdge>), String> {
            let spec = super::parse_hotkey(raw_hotkey)?;
            let (tx, rx) = mpsc::channel();
            let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();
            let stop = Arc::new(AtomicBool::new(false));
            let stop_thread = Arc::clone(&stop);
            let hold = hotkey_mode.eq_ignore_ascii_case("hold");
            // 单独的左/右 Ctrl、Shift、Alt 走实体键状态轮询；RegisterHotKey 不接受纯修饰键。
            // Down/Up 都交给状态机，toggle 模式自动忽略 Up，按住说话模式使用真实松开沿。
            if spec.modifiers == 0
                && matches!(spec.key.as_str(), "lctrl" | "rctrl" | "lshift" | "rshift" | "lalt" | "ralt")
                && spec.modifier_keys.is_empty()
            {
                let watcher = crate::desktop::HeldKeyWatcher::start(spec.vk, tx)
                    .map_err(|e| format!("创建单键热键监听失败: {e}"))?;
                return Ok((Self { stop, thread_id: 0, join: None, watcher: Some(watcher) }, rx));
            }
            let join = std::thread::Builder::new()
                .name("hlz-hotkey".to_string())
                .spawn(move || hotkey_thread_main(spec, hold, tx, ready_tx, stop_thread))
                .map_err(|e| format!("创建热键线程失败: {e}"))?;
            match ready_rx.recv() {
                Ok(Ok(thread_id)) => Ok((Self { stop, thread_id, join: Some(join), watcher: None }, rx)),
                Ok(Err(e)) => {
                    let _ = join.join();
                    Err(e)
                }
                Err(_) => Err("热键线程在就绪前退出".to_string()),
            }
        }

        pub fn stop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(mut watcher) = self.watcher.take() {
                watcher.stop();
            }
            if self.thread_id != 0 {
                unsafe {
                    PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
                }
            }
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }

    impl Drop for HotkeyListener {
        fn drop(&mut self) {
            self.stop();
        }
    }

    fn key_down(vk: i32) -> bool {
        (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
    }

    fn modifier_down(name: &str) -> bool {
        match name {
            "ctrl" => key_down(VK_CONTROL),
            "shift" => key_down(VK_SHIFT),
            "alt" => key_down(VK_MENU),
            "win" => key_down(VK_LWIN) || key_down(VK_RWIN),
            _ => false,
        }
    }

    fn all_keys_down(spec: &ParsedHotkey) -> bool {
        spec.modifier_keys.iter().all(|m| modifier_down(m)) && key_down(spec.vk as i32)
    }

    fn hotkey_thread_main(
        spec: ParsedHotkey,
        hold: bool,
        tx: Sender<TriggerEdge>,
        ready_tx: Sender<Result<u32, String>>,
        stop: Arc<AtomicBool>,
    ) {
        unsafe {
            // 先创建线程消息队列，RegisterHotKey(hwnd=0) 才能把 WM_HOTKEY 投递到本线程。
            let mut msg = Msg::default();
            let _ = PeekMessageW(&mut msg, 0, 0, 0, PM_NOREMOVE);
            if RegisterHotKey(0, HOTKEY_ID, spec.modifiers | super::MOD_NOREPEAT, spec.vk as u32) == 0 {
                let code = GetLastError();
                let hint = if code == ERROR_HOTKEY_ALREADY_REGISTERED {
                    "（热键已被其他程序占用）"
                } else {
                    ""
                };
                let _ = ready_tx.send(Err(format!("RegisterHotKey 失败：热键 {} 无法注册，Win32 错误码 {code}{hint}", spec.key)));
                return;
            }
            let thread_id = GetCurrentThreadId();
            let _ = ready_tx.send(Ok(thread_id));

            let mut held = false;
            'outer: loop {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                if hold && held {
                    if !all_keys_down(&spec) {
                        held = false;
                        let _ = tx.send(TriggerEdge::Up);
                    }
                    let mut queued = Msg::default();
                    while PeekMessageW(&mut queued, 0, 0, 0, PM_REMOVE) != 0 {
                        if queued.message == WM_QUIT {
                            break 'outer;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(8));
                    continue;
                }
                let r = GetMessageW(&mut msg, 0, 0, 0);
                if r <= 0 {
                    break;
                }
                if msg.message == WM_HOTKEY && msg.wparam as i32 == HOTKEY_ID {
                    let _ = tx.send(TriggerEdge::Down);
                    if hold {
                        held = true;
                    }
                }
            }
            let _ = UnregisterHotKey(0, HOTKEY_ID);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_normalization() {
        assert_eq!(normalize_hotkey("Ctrl + Shift + f9"), "ctrl+shift+f9");
        assert_eq!(normalize_hotkey("rctrl"), "rctrl");
        assert_eq!(normalize_hotkey(" LCTRL "), "lctrl");
        assert_eq!(normalize_hotkey("LShift+LAlt+a"), "shift+alt+a");
        assert_eq!(normalize_hotkey("control+win+z"), "ctrl+win+z");
    }

    #[test]
    fn standalone_modifier_hotkeys_keep_their_physical_side() {
        for (name, vk) in [("rctrl", 0xA3), ("lctrl", 0xA2), ("rshift", 0xA1), ("lshift", 0xA0), ("ralt", 0xA5), ("lalt", 0xA4)] {
            let parsed = parse_hotkey(name).expect("single physical modifier must parse");
            assert_eq!(parsed.modifiers, 0);
            assert_eq!(parsed.vk, vk);
            assert_eq!(parsed.key, name);
            assert!(parsed.modifier_keys.is_empty());
        }
        // Generic side-less modifiers and two-modifier chords remain invalid as standalone hotkeys.
        assert!(parse_hotkey("ctrl").is_err());
        assert!(parse_hotkey("shift+alt").is_err());
        // Ordinary keys whose names begin with l/r must stay on the normal main-key path.
        for key in ["left", "right", "r", "l"] {
            let parsed = parse_hotkey(key).unwrap();
            assert_eq!(parsed.modifiers, 0);
            assert!(!matches!(parsed.key.as_str(), "lctrl" | "rctrl" | "lshift" | "rshift" | "lalt" | "ralt"));
        }
    }

    #[test]
    fn virtual_key_lookup() {
        assert_eq!(vk_from_name("rctrl"), Some(0xA3));
        assert_eq!(vk_from_name("F9"), Some(0x78));
        assert_eq!(vk_from_name("a"), Some(0x41));
        assert_eq!(vk_from_name("nope"), None);
        assert_eq!(vk_from_name("space"), Some(0x20));
        assert_eq!(vk_from_name("pageup"), Some(0x21));
    }

    #[test]
    fn parsed_hotkey_maps_to_register_values() {
        let spec = parse_hotkey("Ctrl+Shift+F9").unwrap();
        assert_eq!(spec.modifiers, MOD_CONTROL | MOD_SHIFT);
        assert_eq!(spec.vk, 0x78);
        assert_eq!(spec.modifier_keys, vec!["ctrl".to_string(), "shift".to_string()]);
        assert_eq!(spec.key, "f9");
    }

    #[test]
    fn invalid_hotkeys_are_rejected() {
        assert!(parse_hotkey("").is_err());
        assert!(parse_hotkey("ctrl+shift").is_err());
        assert!(parse_hotkey("ctrl+a+b").is_err());
        assert!(parse_hotkey("hyper+x").is_err());
        assert_eq!(parse_hotkey("F8").unwrap().vk, 0x77);
    }

    #[test]
    fn unicode_events_count_matches_utf16_units() {
        let ev = unicode_key_events("你好A😀");
        assert_eq!(ev.len(), 5);
        assert!(ev.iter().all(|e| e.flags == 0));
    }

    #[test]
    fn engine_failure_classification() {
        assert_eq!(classify_engine_failure("engine unreachable: refused"), ErrorCode::EngineUnreachable);
        assert_eq!(classify_engine_failure("engine returned HTTP 500"), ErrorCode::EngineHttpError);
        assert_eq!(classify_engine_failure("bad json"), ErrorCode::EngineBadResponse);
    }

    #[test]
    fn print_injection_writes_nothing_and_succeeds() {
        assert!(inject_text("print", "hello").is_ok());
        assert!(inject_text("print", "").is_ok());
        assert!(inject_text("bogus", "x").is_err());
    }

    #[derive(Debug, Default)]
    struct FakeClipboard {
        text: Option<String>,
        ops: Vec<String>,
        waits: Vec<u64>,
        pasted: Vec<Option<String>>,
        unicode_calls: Vec<String>,
        fail_write_for: Option<String>,
        fail_paste: bool,
        fail_unicode: bool,
        corrupt_read_after_first_write: bool,
        write_attempts: usize,
        external_change_on_restore_wait: Option<String>,
        external_change_before_paste: Option<String>,
        seq_bump_before_paste: bool,
        target_lost: bool,
        seq: u32,
    }

    impl FakeClipboard {
        fn with_text(text: Option<&str>) -> Self {
            Self { text: text.map(str::to_string), ..Self::default() }
        }
    }

    impl ClipboardIo for FakeClipboard {
        fn read_text(&mut self) -> Option<String> {
            self.ops.push("read".to_string());
            if self.corrupt_read_after_first_write && self.write_attempts == 1 {
                return Some("被目标程序改写的文本".to_string());
            }
            self.text.clone()
        }

        fn write_text(&mut self, text: &str) -> bool {
            self.ops.push(format!("write:{text}"));
            self.write_attempts += 1;
            if self.fail_write_for.as_deref() == Some(text) {
                return false;
            }
            self.text = Some(text.to_string());
            self.seq = self.seq.wrapping_add(1);
            true
        }

        fn send_paste(&mut self) -> bool {
            self.ops.push("paste".to_string());
            if self.fail_paste {
                return false;
            }
            self.pasted.push(self.text.clone());
            true
        }

        fn type_unicode(&mut self, text: &str) -> bool {
            self.ops.push(format!("unicode:{text}"));
            self.unicode_calls.push(text.to_string());
            !self.fail_unicode
        }

        fn wait_ms(&mut self, ms: u64) {
            self.ops.push(format!("wait:{ms}"));
            self.waits.push(ms);
            if ms == CLIPBOARD_PASTE_SETTLE_MS {
                if let Some(external) = &self.external_change_before_paste {
                    self.text = Some(external.clone());
                    self.seq = self.seq.wrapping_add(1);
                }
                if self.seq_bump_before_paste {
                    self.seq = self.seq.wrapping_add(1);
                }
                if self.target_lost {
                    // 由用例在等待前设置 target_lost=true 表示切窗。
                }
            }
            if ms == CLIPBOARD_RESTORE_DELAY_MS {
                if let Some(external) = &self.external_change_on_restore_wait {
                    self.text = Some(external.clone());
                }
            }
        }

        fn clipboard_seq(&mut self) -> Option<u32> {
            Some(self.seq)
        }

        fn target_ok(&mut self) -> bool {
            !self.target_lost
        }
    }

    #[test]
    fn clipboard_success_reads_back_waits_60_800_and_restores_old_text() {
        let mut io = FakeClipboard::with_text(Some("旧剪贴板"));
        assert!(inject_via_clipboard_with(&mut io, "新文本").is_ok());
        assert_eq!(io.text.as_deref(), Some("旧剪贴板"));
        assert_eq!(
            io.ops,
            [
                "read",
                "write:新文本",
                "read",
                "wait:60",
                "read",
                "paste",
                "wait:800",
                "read",
                "write:旧剪贴板",
            ]
        );
        assert_eq!(io.pasted, [Some("新文本".to_string())]);
        assert!(io.unicode_calls.is_empty());
    }

    #[test]
    fn clipboard_without_text_backup_keeps_new_text_and_skips_restore_wait() {
        let mut io = FakeClipboard::with_text(None);
        assert!(inject_via_clipboard_with(&mut io, "新文本").is_ok());
        assert_eq!(io.text.as_deref(), Some("新文本"));
        assert_eq!(io.waits, [CLIPBOARD_PASTE_SETTLE_MS]);
        assert_eq!(
            io.ops,
            ["read", "write:新文本", "read", "wait:60", "read", "paste"]
        );
        assert_eq!(io.pasted, [Some("新文本".to_string())]);
        assert!(io.unicode_calls.is_empty());
    }

    #[test]
    fn clipboard_external_change_during_restore_wait_is_not_overwritten() {
        let mut io = FakeClipboard::with_text(Some("旧剪贴板"));
        io.external_change_on_restore_wait = Some("外部内容".to_string());
        assert!(inject_via_clipboard_with(&mut io, "新文本").is_ok());
        assert_eq!(io.text.as_deref(), Some("外部内容"));
        assert_eq!(io.waits, [60, 800]);
        assert_eq!(
            io.ops,
            ["read", "write:新文本", "read", "wait:60", "read", "paste", "wait:800", "read"]
        );
        assert!(!io.ops.iter().any(|op| op == "write:旧剪贴板"), "外部修改后不得覆盖剪贴板");
    }

    #[test]
    fn clipboard_write_failure_restores_old_text_and_falls_back_to_unicode() {
        let mut io = FakeClipboard::with_text(Some("旧剪贴板"));
        io.fail_write_for = Some("新文本".to_string());
        assert!(inject_via_clipboard_with(&mut io, "新文本").is_ok());
        assert_eq!(io.text.as_deref(), Some("旧剪贴板"));
        assert_eq!(
            io.ops,
            ["read", "write:新文本", "write:旧剪贴板", "unicode:新文本"]
        );
        assert!(io.pasted.is_empty());
        assert!(io.waits.is_empty());
        assert_eq!(io.unicode_calls, ["新文本"]);
    }

    #[test]
    fn clipboard_readback_mismatch_restores_old_text_and_falls_back_to_unicode() {
        let mut io = FakeClipboard::with_text(Some("旧剪贴板"));
        io.corrupt_read_after_first_write = true;
        assert!(inject_via_clipboard_with(&mut io, "新文本").is_ok());
        assert_eq!(io.text.as_deref(), Some("旧剪贴板"));
        assert_eq!(
            io.ops,
            ["read", "write:新文本", "read", "write:旧剪贴板", "unicode:新文本"]
        );
        assert!(io.pasted.is_empty());
        assert_eq!(io.unicode_calls, ["新文本"]);
    }

    #[test]
    fn clipboard_paste_failure_falls_back_without_restore_wait() {
        let mut io = FakeClipboard::with_text(Some("旧剪贴板"));
        io.fail_paste = true;
        assert!(inject_via_clipboard_with(&mut io, "新文本").is_ok());
        assert_eq!(io.text.as_deref(), Some("旧剪贴板"));
        assert_eq!(
            io.ops,
            [
                "read",
                "write:新文本",
                "read",
                "wait:60",
                "read",
                "paste",
                "read",
                "write:旧剪贴板",
                "unicode:新文本"
            ]
        );
        assert_eq!(io.waits, [CLIPBOARD_PASTE_SETTLE_MS]);
        assert!(io.pasted.is_empty());
    }

    #[test]
    fn clipboard_failed_unicode_fallback_returns_error_and_keeps_restored_text() {
        let mut io = FakeClipboard::with_text(Some("旧剪贴板"));
        io.fail_paste = true;
        io.fail_unicode = true;
        let err = inject_via_clipboard_with(&mut io, "新文本").expect_err("应返回回退失败");
        assert!(err.contains("Unicode"), "err={err}");
        assert_eq!(io.text.as_deref(), Some("旧剪贴板"));
        assert_eq!(io.ops.last().map(String::as_str), Some("unicode:新文本"));
    }

    #[test]
    fn clipboard_empty_text_is_noop_and_successive_injections_restore_same_old_text() {
        let mut io = FakeClipboard::with_text(Some("旧剪贴板"));
        assert!(inject_via_clipboard_with(&mut io, "").is_ok());
        assert!(io.ops.is_empty());
        assert!(inject_via_clipboard_with(&mut io, "第一段").is_ok());
        assert!(inject_via_clipboard_with(&mut io, "另一段").is_ok());
        assert_eq!(io.text.as_deref(), Some("旧剪贴板"));
        assert_eq!(io.pasted, [Some("第一段".to_string()), Some("另一段".to_string())]);
        assert!(io.unicode_calls.is_empty());
        assert_eq!(io.waits, [60, 800, 60, 800]);
    }

    /// 真机探针：验证线程级 RegisterHotKey + GetMessageW 消息泵，手动 `--ignored` 运行。
    /// 注意：exe 必须是中等及以上完整性级别（工作区产物带 Low 标签，需复制到普通目录后运行）。
    #[test]
    #[ignore = "registers a real system hotkey; run manually from a Medium-integrity copy"]
    fn hotkey_listener_receives_injected_chord() {
        use std::time::Duration;
        extern "system" {
            fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
        }
        let (mut listener, rx) = win::HotkeyListener::start("ctrl+shift+F9", "toggle").expect("hotkey must register");
        let injector = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(300));
            unsafe {
                keybd_event(0x11, 0, 0, 0);
                keybd_event(0x10, 0, 0, 0);
                keybd_event(0x78, 0, 0, 0);
                std::thread::sleep(Duration::from_millis(80));
                keybd_event(0x78, 0, 2, 0);
                keybd_event(0x10, 0, 2, 0);
                keybd_event(0x11, 0, 2, 0);
            }
        });
        let edge = rx.recv_timeout(Duration::from_secs(4)).expect("WM_HOTKEY must arrive");
        let _ = injector.join();
        assert_eq!(edge, TriggerEdge::Down);
        listener.stop();
    }
}
