//! Windows 桌面杂项：全局按键轮询、WinHTTP、系统静音、提示音、选择文件。
//! 全部是直接 FFI；只给运行时用，单测里不要触发系统副作用。
#![cfg(windows)]

use std::ffi::c_void;
use std::sync::Mutex;
use std::time::Duration;

// ───────────────────────── 全局按键（翻译热键轮询）─────────────────────────

#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(vk: i32) -> i16;
}

/// 某个虚拟键此刻是否按下（GetAsyncKeyState 最高位）。
pub fn is_key_down(vk: u16) -> bool {
    (unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000) != 0
}

// ───────────────────────── 提示音（winmm）─────────────────────────

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(psz_sound: *const u16, hmod: isize, flags: u32) -> i32;
}

const SND_ASYNC: u32 = 0x0001;
const SND_NODEFAULT: u32 = 0x0002;
const SND_FILENAME: u32 = 0x20000;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 异步播放一个 WAV 文件；路径为空返回 false。
pub fn play_wav_async(path: &str) -> bool {
    let p = path.trim();
    if p.is_empty() {
        return false;
    }
    let w = wide(p);
    unsafe { PlaySoundW(w.as_ptr(), 0, SND_FILENAME | SND_ASYNC | SND_NODEFAULT) != 0 }
}

/// 停止当前异步播放。
pub fn stop_sound() {
    unsafe {
        PlaySoundW(std::ptr::null(), 0, 0);
    }
}

// ───────────────────────── 系统静音（Core Audio COM）─────────────────────────

type Hr = i32;

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const CLSID_MM_DEVICE_ENUMERATOR: Guid = Guid {
    data1: 0xBCDE0395,
    data2: 0xE52F,
    data3: 0x467C,
    data4: [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E],
};
const IID_IMM_DEVICE_ENUMERATOR: Guid = Guid {
    data1: 0xA95664D2,
    data2: 0x9614,
    data3: 0x4F35,
    data4: [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6],
};
const IID_IAUDIO_ENDPOINT_VOLUME: Guid = Guid {
    data1: 0x5CDF2C82,
    data2: 0x841E,
    data3: 0x4546,
    data4: [0x97, 0x22, 0x0C, 0xF7, 0x40, 0x78, 0x22, 0x9A],
};
const CLSCTX_ALL: u32 = 23;
const COINIT_MULTITHREADED: u32 = 0;
const RPC_E_CHANGED_MODE: Hr = 0x80010106u32 as i32;

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> Hr;
    fn CoUninitialize();
    fn CoCreateInstance(
        rclsid: *const Guid,
        punk_outer: *mut c_void,
        clsctx: u32,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> Hr;
}

type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
type GetDefaultEndpointFn =
    unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> Hr;
type ActivateFn = unsafe extern "system" fn(
    *mut c_void,
    *const Guid,
    u32,
    *mut c_void,
    *mut *mut c_void,
) -> Hr;
type GetMuteFn = unsafe extern "system" fn(*mut c_void, *mut i32) -> Hr;
type SetMuteFn = unsafe extern "system" fn(*mut c_void, i32, *const Guid) -> Hr;

struct ComPtr(*mut c_void);
impl Drop for ComPtr {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let vtbl = *(self.0 as *const *const usize);
                let release: ReleaseFn = std::mem::transmute(*vtbl.add(2) as usize);
                release(self.0);
            }
        }
    }
}

fn vtable_entry(this: *mut c_void, slot: usize) -> usize {
    unsafe {
        let vtbl = *(this as *const *const usize);
        *vtbl.add(slot)
    }
}

/// 在已初始化 COM 的当前线程上操作默认播放设备的静音开关。
/// 每次调用自己 CoInitializeEx / CoUninitialize（MTA），指针不跨线程。
fn with_endpoint_volume<T>(f: impl FnOnce(*mut c_void) -> Result<T, String>) -> Result<T, String> {
    unsafe {
        let hr = CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED);
        // S_OK=0 / S_FALSE=1 需要配对 CoUninitialize；RPC_E_CHANGED_MODE 说明已初始化，照用但不配对。
        let owned = hr >= 0;
        if hr < 0 && hr != RPC_E_CHANGED_MODE {
            return Err(format!("CoInitializeEx 失败: 0x{:08X}", hr as u32));
        }
        let result = (|| -> Result<T, String> {
            let mut enumerator: *mut c_void = std::ptr::null_mut();
            let hr = CoCreateInstance(
                &CLSID_MM_DEVICE_ENUMERATOR,
                std::ptr::null_mut(),
                CLSCTX_ALL,
                &IID_IMM_DEVICE_ENUMERATOR,
                &mut enumerator,
            );
            if hr < 0 || enumerator.is_null() {
                return Err(format!("创建 MMDeviceEnumerator 失败: 0x{:08X}", hr as u32));
            }
            let enumerator = ComPtr(enumerator);
            let mut device: *mut c_void = std::ptr::null_mut();
            // eRender = 0, eMultimedia = 1：默认播放设备。
            let get_default: GetDefaultEndpointFn = std::mem::transmute(vtable_entry(enumerator.0, 4));
            let hr = get_default(enumerator.0, 0, 1, &mut device);
            if hr < 0 || device.is_null() {
                return Err(format!("取默认播放设备失败: 0x{:08X}", hr as u32));
            }
            let device = ComPtr(device);
            let mut volume: *mut c_void = std::ptr::null_mut();
            let activate: ActivateFn = std::mem::transmute(vtable_entry(device.0, 3));
            let hr = activate(
                device.0,
                &IID_IAUDIO_ENDPOINT_VOLUME,
                CLSCTX_ALL,
                std::ptr::null_mut(),
                &mut volume,
            );
            if hr < 0 || volume.is_null() {
                return Err(format!("取 IAudioEndpointVolume 失败: 0x{:08X}", hr as u32));
            }
            let volume = ComPtr(volume);
            f(volume.0)
        })();
        if owned {
            CoUninitialize();
        }
        result
    }
}

/// 读默认播放设备当前是否静音。
pub fn system_muted() -> Option<bool> {
    with_endpoint_volume(|vol| unsafe {
        let mut mute: i32 = 0;
        let get_mute: GetMuteFn = std::mem::transmute(vtable_entry(vol, 15));
        let hr = get_mute(vol, &mut mute);
        if hr < 0 {
            return Err(format!("GetMute 失败: 0x{:08X}", hr as u32));
        }
        Ok(mute != 0)
    })
    .ok()
}

/// 设置默认播放设备静音状态。
pub fn set_system_muted(mute: bool) -> bool {
    with_endpoint_volume(|vol| unsafe {
        let set_mute: SetMuteFn = std::mem::transmute(vtable_entry(vol, 14));
        let hr = set_mute(vol, if mute { 1 } else { 0 }, std::ptr::null());
        if hr < 0 {
            return Err(format!("SetMute 失败: 0x{:08X}", hr as u32));
        }
        Ok(())
    })
    .is_ok()
}

// ───────────────────────── 选择 WAV 文件（comdlg32）─────────────────────────

#[repr(C)]
struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: isize,
    h_instance: isize,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: isize,
    lpfn_hook: isize,
    lp_template_name: *const u16,
    pv_reserved: *mut c_void,
    dw_reserved: u32,
    flags_ex: u32,
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
}

/// 弹系统文件选择框挑一个 WAV；取消返回 None。owner 为宿主窗口句柄（0 表示无）。
pub fn pick_wav_file(owner: isize) -> Option<String> {
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    let hr = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED) };
    let owned = hr >= 0;
    let result = (|| {
        let filter = wide("WAV 音频\0*.wav\0所有文件\0*.*\0\0");
        let title = wide("选择提示音（WAV）");
        let def_ext = wide("wav");
        let mut file_buf = [0u16; 1024];
        let mut ofn: OpenFileNameW = unsafe { std::mem::zeroed() };
        ofn.l_struct_size = std::mem::size_of::<OpenFileNameW>() as u32;
        ofn.hwnd_owner = owner;
        ofn.lpstr_filter = filter.as_ptr();
        ofn.n_filter_index = 1;
        ofn.lpstr_file = file_buf.as_mut_ptr();
        ofn.n_max_file = file_buf.len() as u32;
        ofn.lpstr_title = title.as_ptr();
        ofn.flags = 0x0008_0000 | 0x0000_1000 | 0x0000_0800 | 0x0000_0008 | 0x0000_0004;
        ofn.lpstr_def_ext = def_ext.as_ptr();
        let ok = unsafe { GetOpenFileNameW(&mut ofn) } != 0;
        if !ok {
            return None;
        }
        let len = file_buf.iter().position(|&c| c == 0).unwrap_or(0);
        if len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&file_buf[..len]))
    })();
    if owned {
        unsafe { CoUninitialize() };
    }
    result
}

// ───────────────────────── WinHTTP：POST JSON ─────────────────────────

#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(
        agent: *const u16,
        access_type: u32,
        proxy: *const u16,
        proxy_bypass: *const u16,
        flags: u32,
    ) -> *mut c_void;
    fn WinHttpConnect(
        session: *mut c_void,
        server: *const u16,
        port: u16,
        reserved: u32,
    ) -> *mut c_void;
    fn WinHttpOpenRequest(
        connect: *mut c_void,
        verb: *const u16,
        object: *const u16,
        version: *const u16,
        referrer: *const u16,
        accept_types: *const *const u16,
        flags: u32,
    ) -> *mut c_void;
    fn WinHttpSendRequest(
        request: *mut c_void,
        headers: *const u16,
        headers_length: u32,
        optional: *mut c_void,
        optional_length: u32,
        total_length: u32,
        context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(request: *mut c_void, reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        request: *mut c_void,
        info_level: u32,
        name: *const u16,
        buffer: *mut c_void,
        buffer_length: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpReadData(
        request: *mut c_void,
        buffer: *mut c_void,
        bytes_to_read: u32,
        bytes_read: *mut u32,
    ) -> i32;
    fn WinHttpSetTimeouts(
        handle: *mut c_void,
        resolve: i32,
        connect: i32,
        send: i32,
        receive: i32,
    ) -> i32;
    fn WinHttpCloseHandle(handle: *mut c_void) -> i32;
}

/// WinHTTP 句柄要用 WinHttpCloseHandle 关闭（COM 的 Release 不适用）。
struct HttpHandle(*mut c_void);
impl Drop for HttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
}

fn winhttp_last_error(what: &str) -> String {
    format!("{what}失败（WinHTTP 错误 {}）", unsafe { GetLastError() })
}

/// 把 URL 拆成（是否 https，主机，端口，路径含查询）。
fn split_http_url(url: &str) -> Result<(bool, String, u16, String), String> {
    let u = url.trim();
    let (secure, rest) = if let Some(r) = u.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = u.strip_prefix("http://") {
        (false, r)
    } else {
        return Err("仅支持 http:// 或 https:// 开头的地址".to_string());
    };
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].to_string()),
        None => (rest, "/".to_string()),
    };
    if authority.is_empty() || authority.contains('@') {
        return Err("地址里的主机部分无效".to_string());
    }
    let default_port = if secure { 443 } else { 80 };
    let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
        // IPv6 字面量：[::1]:1234
        let end = stripped.find(']').ok_or_else(|| "IPv6 地址缺少 ]".to_string())?;
        let host = &stripped[..end];
        let tail = &stripped[end + 1..];
        let port = match tail.strip_prefix(':') {
            Some(p) => p.parse::<u16>().map_err(|_| "端口号无效".to_string())?,
            None if tail.is_empty() => default_port,
            None => return Err("地址格式无效".to_string()),
        };
        (host.to_string(), port)
    } else if let Some(i) = authority.rfind(':') {
        let port = authority[i + 1..]
            .parse::<u16>()
            .map_err(|_| "端口号无效".to_string())?;
        (authority[..i].to_string(), port)
    } else {
        (authority.to_string(), default_port)
    };
    if host.is_empty() {
        return Err("地址缺少主机名".to_string());
    }
    Ok((secure, host, port, path))
}

/// 直连（不走系统代理）POST 一段 JSON，返回（HTTP 状态码，响应全文）。
pub fn http_post_json(url: &str, body: &str, timeout_ms: u32) -> Result<(u16, String), String> {
    let (secure, host, port, path) = split_http_url(url)?;
    let agent = wide("hlz-rust/0.1");
    let host_w = wide(&host);
    let verb = wide("POST");
    let path_w = wide(&path);
    let headers = wide("Content-Type: application/json; charset=utf-8\r\n");
    let t = timeout_ms.min(i32::MAX as u32) as i32;

    unsafe {
        // WINHTTP_ACCESS_TYPE_NO_PROXY = 1：翻译端点常在本机，绕开系统代理更可靠。
        let session = WinHttpOpen(agent.as_ptr(), 1, std::ptr::null(), std::ptr::null(), 0);
        if session.is_null() {
            return Err(winhttp_last_error("初始化网络会话"));
        }
        let session = HttpHandle(session);
        WinHttpSetTimeouts(session.0, t, t, t, t);
        let connect = WinHttpConnect(session.0, host_w.as_ptr(), port, 0);
        if connect.is_null() {
            return Err(winhttp_last_error("连接服务器"));
        }
        let connect = HttpHandle(connect);
        let flags = if secure { 0x0080_0000 } else { 0 };
        let request = WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            flags,
        );
        if request.is_null() {
            return Err(winhttp_last_error("创建请求"));
        }
        let request = HttpHandle(request);
        let len = body.len() as u32;
        let sent = WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            u32::MAX, // -1：头字符串以 NUL 结尾
            body.as_ptr() as *mut c_void,
            len,
            len,
            0,
        );
        if sent == 0 {
            return Err(winhttp_last_error("发送请求"));
        }
        if WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0 {
            return Err(winhttp_last_error("等待响应"));
        }
        let mut status: u32 = 0;
        let mut status_len: u32 = 4;
        let queried = WinHttpQueryHeaders(
            request.0,
            0x2000_0000 | 19, // WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER
            std::ptr::null(),
            &mut status as *mut u32 as *mut c_void,
            &mut status_len,
            std::ptr::null_mut(),
        );
        if queried == 0 {
            return Err(winhttp_last_error("读取状态码"));
        }
        let mut body_out: Vec<u8> = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let mut got: u32 = 0;
            let ok = WinHttpReadData(
                request.0,
                buf.as_mut_ptr() as *mut c_void,
                buf.len() as u32,
                &mut got,
            );
            if ok == 0 {
                return Err(winhttp_last_error("读取响应正文"));
            }
            if got == 0 {
                break;
            }
            body_out.extend_from_slice(&buf[..got as usize]);
            if body_out.len() > 4 * 1024 * 1024 {
                return Err("响应体过大（超过 4MB）".to_string());
            }
        }
        Ok((
            status as u16,
            String::from_utf8_lossy(&body_out).into_owned(),
        ))
    }
}

// ───────────────────────── 运行时静音守卫 ─────────────────────────

/// 记住进入录音前的静音状态；恢复时只还原这一位，不改用户音量。
#[derive(Default)]
pub struct MuteGuard {
    saved: Mutex<Option<bool>>,
}

impl MuteGuard {
    /// 进入录音：若原来是“不静音”，就静音并记住；原来已静音则不动。
    pub fn engage(&self) -> bool {
        let mut slot = match self.saved.lock() {
            Ok(g) => g,
            Err(_) => return false,
        };
        if slot.is_some() {
            return false;
        }
        match system_muted() {
            Some(original) => {
                if set_system_muted(true) {
                    *slot = Some(original);
                    true
                } else {
                    false
                }
            }
            None => false,
        }
    }

    /// 离开录音：还原进入前的静音位。
    pub fn release(&self) {
        let saved = self.saved.lock().ok().and_then(|mut g| g.take());
        if let Some(original) = saved {
            set_system_muted(original);
        }
    }
}

impl Drop for MuteGuard {
    fn drop(&mut self) {
        self.release();
    }
}

/// 轮询单键热键的按下/松开沿，每 12ms 看一次。仅用于单修饰键（如右 Shift）。
pub struct HeldKeyWatcher {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl HeldKeyWatcher {
    pub fn start(
        vk: u16,
        tx: std::sync::mpsc::Sender<crate::TriggerEdge>,
    ) -> std::io::Result<Self> {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = Arc::clone(&stop);
        let join = std::thread::Builder::new()
            .name("hlz-key-watch".to_string())
            .spawn(move || {
                // 启动时已经按住不算一次新的按下；等释放再按才产生触发沿。
                let mut was_down = (unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000) != 0;
                while !stop_thread.load(Ordering::SeqCst) {
                    let down = (unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000) != 0;
                    if down != was_down {
                        was_down = down;
                        let edge = if down {
                            crate::TriggerEdge::Down
                        } else {
                            crate::TriggerEdge::Up
                        };
                        if tx.send(edge).is_err() {
                            break;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(12));
                }
            })?;
        Ok(Self {
            stop,
            join: Some(join),
        })
    }

    pub fn stop(&mut self) {
        self.stop
            .store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for HeldKeyWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::{http_post_json, split_http_url};

    #[test]
    fn url_split_handles_common_endpoints() {
        assert_eq!(
            split_http_url("http://127.0.0.1:1234/v1/chat/completions").unwrap(),
            (false, "127.0.0.1".to_string(), 1234, "/v1/chat/completions".to_string())
        );
        assert_eq!(
            split_http_url("https://api.example.com").unwrap(),
            (true, "api.example.com".to_string(), 443, "/".to_string())
        );
        assert_eq!(
            split_http_url("http://[::1]:8080/x?y=1").unwrap(),
            (false, "::1".to_string(), 8080, "/x?y=1".to_string())
        );
        assert!(split_http_url("ftp://x").is_err());
        assert!(split_http_url("http://").is_err());
        assert!(split_http_url("http://host:notaport/").is_err());
    }

    #[test]
    fn post_json_roundtrip_against_local_server() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            sock.set_read_timeout(Some(std::time::Duration::from_secs(3))).unwrap();
            let n = sock.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            // 读完 body：Content-Length 之后的内容
            let body = match req.find("\r\n\r\n") {
                Some(i) => req[i + 4..].to_string(),
                None => String::new(),
            };
            let cl = req
                .lines()
                .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                .unwrap_or(0);
            let mut body = body;
            while body.len() < cl {
                let m = sock.read(&mut buf).unwrap_or(0);
                if m == 0 { break; }
                body.push_str(&String::from_utf8_lossy(&buf[..m]));
            }
            let reply_json = format!("{{\"echo\":{}}}", serde_json_quote(&body));
            let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", reply_json.len(), reply_json);
            let _ = sock.write_all(resp.as_bytes());
            req
        });
        let (status, text) = http_post_json(&format!("http://127.0.0.1:{port}/v1/chat/completions"), "{\"hello\":\"世界\"}", 3000).unwrap();
        let req = server.join().unwrap();
        assert_eq!(status, 200);
        assert!(text.contains("世界"), "响应应包含回显的中文: {text}");
        assert!(req.starts_with("POST /v1/chat/completions HTTP/1.1"), "请求行: {}", req.lines().next().unwrap_or(""));
        assert!(req.to_ascii_lowercase().contains("content-type: application/json"));
    }

    fn serde_json_quote(s: &str) -> String {
        let mut out = String::from("\"");
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                _ => out.push(c),
            }
        }
        out.push('"');
        out
    }
}

// ───────────────────────── 取选中文本（Ctrl+C + 剪贴板）─────────────────────────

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
struct KeyboardInput {
    kind: u32,
    union_: InputUnion,
}

#[link(name = "user32")]
extern "system" {
    fn SendInput(count: u32, inputs: *const KeyboardInput, size: i32) -> u32;
    #[link_name = "GetClipboardSequenceNumber"]
    fn clipboard_sequence_number() -> u32;
}

fn send_ctrl_combo(key_vk: u16) -> bool {
    let key = |vk: u16, flags: u32| KeyboardInput {
        kind: 1, // INPUT_KEYBOARD
        union_: InputUnion {
            key: KeybdInput { vk, scan: 0, flags, time: 0, extra: 0 },
        },
    };
    let inputs = [
        key(0x11, 0),
        key(key_vk, 0),
        key(key_vk, 0x0002),
        key(0x11, 0x0002),
    ];
    unsafe { SendInput(4, inputs.as_ptr(), std::mem::size_of::<KeyboardInput>() as i32) == 4 }
}

/// 对当前前台窗口按 Ctrl+C 取选中文本。会临时用剪贴板，取完把原纯文本剪贴板还原。
/// 返回 None 表示没取到（选区为空或应用没复制）；不改变用户最终剪贴板内容。
pub fn copy_selected_text(timeout: Duration) -> Option<String> {
    use super::win;
    let seq_before = unsafe { clipboard_sequence_number() };
    let saved = win::clipboard_text();
    let can_restore = win::clipboard_is_plain_text_replaceable();
    // 先放一个哨兵文本：即使应用复制的内容和剪贴板原来一样，序号也会变化。
    const SENTINEL: &str = "\u{2063}hlz-capture\u{2063}";
    if can_restore {
        win::set_clipboard_text(SENTINEL);
    }
    if !send_ctrl_combo(0x43) {
        if can_restore {
            if let Some(old) = &saved {
                win::set_clipboard_text(old);
            }
        }
        return None;
    }
    let started = std::time::Instant::now();
    let armed_before = unsafe { clipboard_sequence_number() };
    let mut changed = false;
    while started.elapsed() < timeout {
        if unsafe { clipboard_sequence_number() } != armed_before {
            changed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    // 剪贴板序号变了之后，内容可能还在写入，稍等再读。
    std::thread::sleep(Duration::from_millis(50));
    let captured = if changed { win::clipboard_text() } else { None };
    if can_restore {
        if let Some(old) = &saved {
            if win::clipboard_text().as_deref() != Some(old.as_str()) {
                win::set_clipboard_text(old);
            }
        }
    }
    let _ = seq_before;
    let text = captured.unwrap_or_default();
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed == SENTINEL || trimmed.chars().count() > 8000 {
        return None;
    }
    Some(trimmed.to_string())
}
