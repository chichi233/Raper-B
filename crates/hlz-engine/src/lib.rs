//! 本机 `audio.cpp` 引擎的 HTTP 客户端。
//!
//! 硬约束：只允许回环地址；直接使用 `TcpStream`，完全绕过系统代理/环境变量；
//! 不跟随任何重定向。仅依赖 `serde_json`（不引入 TLS/HTTP 大依赖）。

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use thiserror::Error;

pub const DEFAULT_PORT: u16 = 18477;
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
pub const TRANSCRIBE_TIMEOUT: Duration = Duration::from_secs(120);
pub const HEALTH_TIMEOUT: Duration = Duration::from_secs(2);
/// 单次响应正文硬上限，防止异常服务端把守护进程内存耗尽。
pub const MAX_RESPONSE_BYTES: usize = 32 * 1024 * 1024;
const MAX_HEADER_BYTES: usize = 64 * 1024;
const POLL_SLICE: Duration = Duration::from_millis(100);

/// 可克隆的取消令牌：转写线程与协调器共享，设置后网络读写循环尽快退出。
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
}

impl CancelToken {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum EngineError {
    #[error("invalid engine base url `{0}`: only loopback http://127.0.0.1:<port>, http://localhost:<port>, http://[::1]:<port> are allowed")]
    InvalidBase(String),
    #[error("engine unreachable: {0}")]
    Unreachable(String),
    #[error("engine returned HTTP {status}: {body}")]
    HttpStatus { status: u16, body: String },
    #[error("engine response invalid: {0}")]
    BadResponse(String),
    #[error("io error: {0}")]
    Io(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineUri {
    /// 主机字面量：127.0.0.1 / localhost / [::1]
    pub host: String,
    pub port: u16,
}

impl EngineUri {
    /// 解析并校验基址。只接受 `http://<loopback>:<port>`，路径必须为空或 `/`。
    pub fn parse(base: &str) -> Result<Self, EngineError> {
        let invalid = || EngineError::InvalidBase(base.to_string());
        let rest = base.strip_prefix("http://").ok_or_else(invalid)?;
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        if !(path.is_empty() || path == "/") {
            return Err(invalid());
        }
        if authority.contains('@') {
            return Err(invalid());
        }
        let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
            let end = stripped.find(']').ok_or_else(invalid)?;
            let host = &stripped[..end];
            if host != "::1" {
                return Err(invalid());
            }
            let tail = &stripped[end + 1..];
            let port = tail.strip_prefix(':').ok_or_else(invalid)?;
            (host.to_string(), port)
        } else {
            let (host, port) = authority.rsplit_once(':').ok_or_else(invalid)?;
            if host != "127.0.0.1" && host != "localhost" {
                return Err(invalid());
            }
            (host.to_string(), port)
        };
        let port: u16 = port.parse().map_err(|_| invalid())?;
        if port == 0 {
            return Err(invalid());
        }
        Ok(Self { host, port })
    }

    #[must_use]
    pub fn base(&self) -> String {
        if self.host == "::1" {
            format!("http://[::1]:{}", self.port)
        } else {
            format!("http://{}:{}", self.host, self.port)
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Health {
    pub status: String,
    #[serde(default)]
    pub backend: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub models: u32,
}

impl Health {
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.status == "ok"
    }
}

#[derive(Debug, Clone)]
pub struct TranscribeRequest {
    pub wav: Vec<u8>,
    pub model: String,
    pub language: String,
    pub prompt: String,
}

/// 流式转写结果：最终文本 + 增量片段（用于实时预览，不参与最终注入）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TranscriptResult {
    pub text: String,
    pub deltas: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct EngineClient {
    uri: EngineUri,
}

impl EngineClient {
    pub fn new(base: &str) -> Result<Self, EngineError> {
        Ok(Self { uri: EngineUri::parse(base)? })
    }

    pub fn from_port(port: u16) -> Result<Self, EngineError> {
        Self::new(&format!("http://127.0.0.1:{port}"))
    }

    #[must_use]
    pub fn base(&self) -> String {
        self.uri.base()
    }

    pub fn health(&self) -> Result<Health, EngineError> {
        let resp = self.http_request("GET", "/health", None, &[], HEALTH_TIMEOUT, None)?;
        if resp.status != 200 {
            return Err(EngineError::HttpStatus { status: resp.status, body: String::from_utf8_lossy(&resp.body).chars().take(200).collect() });
        }
        let h: Health = serde_json::from_slice(&resp.body).map_err(|e| EngineError::BadResponse(e.to_string()))?;
        if !h.is_ok() {
            return Err(EngineError::BadResponse(format!("status={}", h.status)));
        }
        Ok(h)
    }

    /// 一次性转写；服务端若返回 SSE（`text/event-stream` 或数据以 `data:` 开头）则解析最终文本。
    pub fn transcribe(&self, req: &TranscribeRequest) -> Result<TranscriptResult, EngineError> {
        self.transcribe_with_cancel(req, None)
    }

    /// 可取消的一次性转写。当前只走完整响应：流式模式在服务层禁用，
    /// 若服务端仍返回 SSE，则必须有唯一的 `transcript.text.done` 终帧。
    pub fn transcribe_with_cancel(
        &self,
        req: &TranscribeRequest,
        cancel: Option<&CancelToken>,
    ) -> Result<TranscriptResult, EngineError> {
        let boundary = format!("----hlz{:016x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        let mut body = Vec::with_capacity(req.wav.len() + 1024);
        // file 字段
        body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n").as_bytes());
        body.extend_from_slice(&req.wav);
        body.extend_from_slice(b"\r\n");
        for (name, value) in [("model", &req.model), ("language", &req.language), ("prompt", &req.prompt)] {
            body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes());
            body.extend_from_slice(value.as_bytes());
            body.extend_from_slice(b"\r\n");
        }
        body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
        let content_type = format!("multipart/form-data; boundary={boundary}");
        let resp = self.http_request(
            "POST",
            "/v1/audio/transcriptions",
            Some(&content_type),
            &body,
            TRANSCRIBE_TIMEOUT,
            cancel,
        )?;
        if resp.status != 200 {
            return Err(EngineError::HttpStatus { status: resp.status, body: String::from_utf8_lossy(&resp.body).chars().take(300).collect() });
        }
        let ct = resp.content_type.to_ascii_lowercase();
        if ct.contains("text/event-stream") || resp.body.starts_with(b"data:") || resp.body.starts_with(b"event:") {
            let text = String::from_utf8_lossy(&resp.body);
            parse_sse_transcript(&text)
        } else {
            let v: Value = serde_json::from_slice(&resp.body).map_err(|e| EngineError::BadResponse(e.to_string()))?;
            if let Some(err) = v.get("error") {
                return Err(EngineError::BadResponse(err.to_string()));
            }
            let text = v.get("text").and_then(Value::as_str).ok_or_else(|| EngineError::BadResponse("missing `text` field".into()))?;
            Ok(TranscriptResult { text: text.to_string(), deltas: Vec::new() })
        }
    }

    fn http_request(
        &self,
        method: &str,
        path: &str,
        content_type: Option<&str>,
        body: &[u8],
        timeout: Duration,
        cancel: Option<&CancelToken>,
    ) -> Result<HttpResponse, EngineError> {
        let deadline = Instant::now() + timeout;
        let cancelled = || cancel.is_some_and(CancelToken::is_cancelled);
        if cancelled() {
            return Err(EngineError::BadResponse("cancelled".into()));
        }
        let addr = resolve_loopback(&self.uri, timeout)?;
        let mut stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT.min(timeout)).map_err(|e| EngineError::Unreachable(e.to_string()))?;
        let _ = stream.set_nodelay(true);
        let host_header = if self.uri.host == "::1" { format!("[::1]:{}", self.uri.port) } else { format!("{}:{}", self.uri.host, self.uri.port) };
        let mut head = format!("{method} {path} HTTP/1.1\r\nHost: {host_header}\r\nUser-Agent: hlz-rust/0.1\r\nAccept: application/json, text/event-stream\r\nConnection: close\r\n");
        if let Some(ct) = content_type {
            head.push_str(&format!("Content-Type: {ct}\r\n"));
        }
        if method != "GET" {
            head.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        head.push_str("\r\n");
        if cancelled() {
            return Err(EngineError::BadResponse("cancelled".into()));
        }
        write_all_interruptible(&mut stream, head.as_bytes(), deadline, cancel)?;
        write_all_interruptible(&mut stream, body, deadline, cancel)?;

        let mut raw = Vec::with_capacity(4096);
        let header_end;
        loop {
            if let Some(pos) = find_subslice(&raw, b"\r\n\r\n") {
                header_end = pos + 4;
                break;
            }
            if raw.len() > MAX_HEADER_BYTES {
                return Err(EngineError::BadResponse("response headers too large".into()));
            }
            match read_interruptible(&mut stream, &mut raw, deadline, cancel)? {
                ReadOutcome::Eof => {
                    return Err(EngineError::BadResponse(
                        "connection closed before response headers".into(),
                    ))
                }
                ReadOutcome::Data(n) => {
                    if raw.len() > MAX_HEADER_BYTES && find_subslice(&raw, b"\r\n\r\n").is_none() {
                        return Err(EngineError::BadResponse("response headers too large".into()));
                    }
                    if n == 0 {
                        return Err(EngineError::BadResponse("empty read".into()));
                    }
                }
            }
        }
        let head_text = String::from_utf8_lossy(&raw[..header_end - 4]).to_string();
        let mut lines = head_text.split("\r\n");
        let status_line = lines.next().ok_or_else(|| EngineError::BadResponse("empty status line".into()))?;
        let status: u16 = status_line.split_whitespace().nth(1).and_then(|s| s.parse().ok()).ok_or_else(|| EngineError::BadResponse(format!("bad status line `{status_line}`")))?;
        let mut content_length: Option<usize> = None;
        let mut chunked = false;
        let mut saw_transfer_encoding = false;
        let mut content_type = String::new();
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim();
                if key == "content-length" {
                    let parsed = val.parse::<usize>().map_err(|_| {
                        EngineError::BadResponse("invalid Content-Length header".into())
                    })?;
                    if content_length.is_some_and(|old| old != parsed) {
                        return Err(EngineError::BadResponse(
                            "conflicting Content-Length headers".into(),
                        ));
                    }
                    content_length = Some(parsed);
                } else if key == "transfer-encoding" {
                    saw_transfer_encoding = true;
                    chunked = val.to_ascii_lowercase().contains("chunked");
                } else if key == "content-type" {
                    content_type = val.to_string();
                }
            }
        }
        let mut body_bytes: Vec<u8> = raw[header_end..].to_vec();
        if body_bytes.len() > MAX_RESPONSE_BYTES {
            return Err(EngineError::BadResponse("response body too large".into()));
        }
        if chunked {
            // 严格分块：必须看到 0 长度块及其终止空行，缺字节/坏帧一律失败。
            loop {
                match decode_chunked_strict(&body_bytes) {
                    Ok(Some(decoded)) => {
                        body_bytes = decoded;
                        break;
                    }
                    Ok(None) => {
                        let before = body_bytes.len();
                        match read_interruptible(&mut stream, &mut body_bytes, deadline, cancel)? {
                            ReadOutcome::Eof => {
                                return Err(EngineError::BadResponse(
                                    "truncated chunked response (missing terminal chunk)".into(),
                                ))
                            }
                            ReadOutcome::Data(_) => {}
                        }
                        if body_bytes.len() > MAX_RESPONSE_BYTES {
                            return Err(EngineError::BadResponse("response body too large".into()));
                        }
                        if body_bytes.len() == before {
                            return Err(EngineError::BadResponse("empty read".into()));
                        }
                    }
                    Err(e) => return Err(e),
                }
            }
        } else if let Some(len) = content_length {
            if len > MAX_RESPONSE_BYTES {
                return Err(EngineError::BadResponse("response body too large".into()));
            }
            while body_bytes.len() < len {
                match read_interruptible(&mut stream, &mut body_bytes, deadline, cancel)? {
                    ReadOutcome::Eof => {
                        return Err(EngineError::BadResponse(format!(
                            "truncated response body: expected {len} bytes, got {}",
                            body_bytes.len()
                        )))
                    }
                    ReadOutcome::Data(_) => {}
                }
            }
            body_bytes.truncate(len);
        } else if saw_transfer_encoding {
            return Err(EngineError::BadResponse(
                "unsupported Transfer-Encoding (expected chunked)".into(),
            ));
        } else {
            loop {
                match read_interruptible(&mut stream, &mut body_bytes, deadline, cancel)? {
                    ReadOutcome::Eof => break,
                    ReadOutcome::Data(_) => {}
                }
                if body_bytes.len() > MAX_RESPONSE_BYTES {
                    return Err(EngineError::BadResponse("response body too large".into()));
                }
            }
        }
        Ok(HttpResponse { status, content_type, body: body_bytes })
    }
}

enum ReadOutcome {
    Eof,
    Data(usize),
}

fn remaining(deadline: Instant, cancel: Option<&CancelToken>) -> Result<Duration, EngineError> {
    if cancel.is_some_and(CancelToken::is_cancelled) {
        return Err(EngineError::BadResponse("cancelled".into()));
    }
    let now = Instant::now();
    if now >= deadline {
        return Err(EngineError::Io("request deadline exceeded".into()));
    }
    Ok(deadline - now)
}

fn write_all_interruptible(
    stream: &mut TcpStream,
    mut bytes: &[u8],
    deadline: Instant,
    cancel: Option<&CancelToken>,
) -> Result<(), EngineError> {
    while !bytes.is_empty() {
        let left = remaining(deadline, cancel)?;
        let _ = stream.set_write_timeout(Some(left.min(POLL_SLICE)));
        match stream.write(bytes) {
            Ok(0) => return Err(EngineError::Io("write returned zero bytes".into())),
            Ok(n) => bytes = &bytes[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) =>
            {
                continue
            }
            Err(e) => return Err(EngineError::Io(e.to_string())),
        }
    }
    Ok(())
}

fn read_interruptible(
    stream: &mut TcpStream,
    out: &mut Vec<u8>,
    deadline: Instant,
    cancel: Option<&CancelToken>,
) -> Result<ReadOutcome, EngineError> {
    let mut buf = [0u8; 16384];
    loop {
        let left = remaining(deadline, cancel)?;
        let _ = stream.set_read_timeout(Some(left.min(POLL_SLICE)));
        match stream.read(&mut buf) {
            Ok(0) => return Ok(ReadOutcome::Eof),
            Ok(n) => {
                out.extend_from_slice(&buf[..n]);
                return Ok(ReadOutcome::Data(n));
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) =>
            {
                continue
            }
            Err(e) => return Err(EngineError::Io(e.to_string())),
        }
    }
}

struct HttpResponse {
    status: u16,
    content_type: String,
    body: Vec<u8>,
}

fn resolve_loopback(uri: &EngineUri, _timeout: Duration) -> Result<SocketAddr, EngineError> {
    // 只解析回环字面量，不走任意 DNS。
    let (ip, port) = match uri.host.as_str() {
        "127.0.0.1" => ("127.0.0.1", uri.port),
        "localhost" => ("127.0.0.1", uri.port),
        "::1" => ("[::1]", uri.port),
        _ => return Err(EngineError::InvalidBase(uri.base())),
    };
    (ip, port)
        .to_socket_addrs()
        .map_err(|e| EngineError::Unreachable(e.to_string()))?
        .next()
        .ok_or_else(|| EngineError::Unreachable("no loopback address".into()))
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// 严格分块解码：`Ok(None)` 表示还缺字节，`Err` 表示帧格式错误/越界。
pub fn decode_chunked_strict(input: &[u8]) -> Result<Option<Vec<u8>>, EngineError> {
    let mut out = Vec::new();
    let mut rest = input;
    loop {
        let Some(line_end) = find_subslice(rest, b"\r\n") else {
            return Ok(None);
        };
        if line_end > 64 {
            return Err(EngineError::BadResponse("chunk size line too long".into()));
        }
        let size_line = std::str::from_utf8(&rest[..line_end])
            .map_err(|_| EngineError::BadResponse("non-utf8 chunk size".into()))?;
        let size_hex = size_line.split(';').next().unwrap_or("").trim();
        if size_hex.is_empty() {
            return Err(EngineError::BadResponse("empty chunk size".into()));
        }
        let size = usize::from_str_radix(size_hex, 16)
            .map_err(|_| EngineError::BadResponse("invalid chunk size".into()))?;
        rest = &rest[line_end + 2..];
        if size == 0 {
            // 终止块后必须有空行；支持零个或多个 trailer 行。
            if rest.starts_with(b"\r\n") {
                return Ok(Some(out));
            }
            if !rest.windows(2).any(|w| w == b"\r\n") {
                return Ok(None);
            }
            let mut trailer = rest;
            loop {
                let Some(end) = find_subslice(trailer, b"\r\n") else {
                    return Ok(None);
                };
                if end == 0 {
                    return Ok(Some(out));
                }
                trailer = &trailer[end + 2..];
            }
        }
        if out.len().saturating_add(size) > MAX_RESPONSE_BYTES {
            return Err(EngineError::BadResponse("response body too large".into()));
        }
        if rest.len() < size + 2 {
            return Ok(None);
        }
        out.extend_from_slice(&rest[..size]);
        if &rest[size..size + 2] != b"\r\n" {
            return Err(EngineError::BadResponse("missing CRLF after chunk data".into()));
        }
        rest = &rest[size + 2..];
    }
}

/// 兼容旧调用名：不完整或坏分块在严格模式下返回 `None`。
#[must_use]
pub fn decode_chunked_lenient(input: &[u8]) -> Option<Vec<u8>> {
    decode_chunked_strict(input).ok().flatten()
}

/// 旧入口保留为空壳兼容名：流式预览禁用后不应再调用。
#[deprecated(note = "use EngineClient::transcribe; streaming preview is disabled")]
pub fn parse_sse_preview(_body: &str) -> Result<TranscriptResult, EngineError> {
    Err(EngineError::BadResponse("streaming preview disabled".into()))
}

/// 解析 /v1/audio/transcriptions 的 SSE 响应。规则：
/// - 只接受完整事件帧，坏 JSON/未知终帧结构一律失败；
/// - `transcript.text.done` 是唯一权威最终文本，必须恰好出现一次；
/// - `delta` 只收集用于诊断/预览，不能代替终帧；
/// - `error` 事件转为错误；末尾未以空行结束的半帧视为截断。
pub fn parse_sse_transcript(body: &str) -> Result<TranscriptResult, EngineError> {
    let mut deltas = Vec::new();
    let mut done_text: Option<String> = None;
    let mut current_event = String::new();
    let mut data_lines: Vec<String> = Vec::new();

    let mut flush = |event: &mut String, data: &mut Vec<String>| -> Result<(), EngineError> {
        if data.is_empty() {
            event.clear();
            return Ok(());
        }
        let payload = data.join("\n");
        let ev = std::mem::take(event);
        let joined = payload.trim();
        if joined == "[DONE]" {
            data.clear();
            return Ok(());
        }
        match serde_json::from_str::<Value>(joined) {
            Ok(v) => {
                let ty = v.get("type").and_then(Value::as_str).unwrap_or(ev.as_str());
                if ty == "transcript.text.done" {
                    let text = v
                        .get("text")
                        .and_then(Value::as_str)
                        .ok_or_else(|| EngineError::BadResponse("done event missing text".into()))?;
                    if done_text.is_some() {
                        return Err(EngineError::BadResponse(
                            "duplicate transcript.text.done event".into(),
                        ));
                    }
                    done_text = Some(text.to_string());
                } else if ty == "transcript.text.delta" || ty == "delta" {
                    if let Some(d) = v.get("delta").and_then(Value::as_str) {
                        deltas.push(d.to_string());
                    } else {
                        return Err(EngineError::BadResponse("delta event missing delta".into()));
                    }
                } else if ty == "error" || v.get("error").is_some() {
                    let message = v
                        .get("error")
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "engine error event".to_string());
                    data.clear();
                    return Err(EngineError::BadResponse(message));
                }
            }
            Err(_) => {
                return Err(EngineError::BadResponse(
                    "non-JSON SSE data frame".into(),
                ));
            }
        }
        data.clear();
        Ok(())
    };

    for raw_line in body.lines() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line.is_empty() {
            flush(&mut current_event, &mut data_lines)?;
        } else if let Some(rest) = line.strip_prefix("event:") {
            current_event = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("data:") {
            data_lines.push(rest.strip_prefix(' ').unwrap_or(rest).to_string());
        }
    }
    if !current_event.is_empty() || !data_lines.is_empty() {
        return Err(EngineError::BadResponse(
            "truncated SSE frame at end of body".into(),
        ));
    }
    flush(&mut current_event, &mut data_lines)?;

    let text = done_text.ok_or_else(|| {
        EngineError::BadResponse("missing transcript.text.done final event".into())
    })?;
    Ok(TranscriptResult { text, deltas })
}

/// 生成最小 WAV 头 + PCM，供旧版接口或测试使用（16 kHz/mono/s16le）。
#[must_use]
pub fn wrap_wav_pcm16(pcm: &[u8]) -> Vec<u8> {
    let data_len = (pcm.len() as u32) & !1;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&16_000u32.to_le_bytes());
    out.extend_from_slice(&(16_000u32 * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&pcm[..data_len as usize]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn uri_accepts_only_loopback() {
        assert!(EngineUri::parse("http://127.0.0.1:8477").is_ok());
        assert!(EngineUri::parse("http://localhost:8477").is_ok());
        assert!(EngineUri::parse("http://[::1]:8477").is_ok());
        for bad in [
            "https://127.0.0.1:8477",
            "http://192.0.2.1:8477",
            "http://127.0.0.1.evil.com:8477",
            "http://127.0.0.1:8477@evil.com",
            "http://127.0.0.1:0",
            "http://127.0.0.1:8477/api",
            "http://user@127.0.0.1:8477",
        ] {
            assert!(matches!(EngineUri::parse(bad), Err(EngineError::InvalidBase(_))), "should reject {bad}");
        }
    }

    #[test]
    fn sse_done_is_authoritative() {
        let body = "event: transcript.text.delta\ndata: {\"type\":\"transcript.text.delta\",\"delta\":\"你\"}\n\nevent: transcript.text.delta\r\ndata: {\"type\":\"transcript.text.delta\",\"delta\":\"好\"}\r\n\r\ndata: {\"type\":\"transcript.text.done\",\"text\":\"你好，世界。\"}\n\ndata: [DONE]\n\n";
        let r = parse_sse_transcript(body).unwrap();
        assert_eq!(r.text, "你好，世界。");
        assert_eq!(r.deltas, vec!["你", "好"]);
    }

    #[test]
    fn sse_done_without_type_uses_event_name_and_rejects_incomplete_streams() {
        let body = "event: transcript.text.done\ndata: {\"text\":\"最终\"}\n\n";
        assert_eq!(parse_sse_transcript(body).unwrap().text, "最终");
        let err = "event: error\ndata: {\"error\":\"model not loaded\"}\n\n";
        assert!(matches!(parse_sse_transcript(err), Err(EngineError::BadResponse(_))));
        let only_delta = "data: {\"type\":\"transcript.text.delta\",\"delta\":\"ab\"}\n\ndata: {\"type\":\"transcript.text.delta\",\"delta\":\"c\"}\n\n";
        assert!(matches!(parse_sse_transcript(only_delta), Err(EngineError::BadResponse(_))));
        let done_only = "data: {\"type\":\"transcript.text.done\",\"text\":\"final\"}\n\n";
        let no_blank = done_only.trim_end();
        assert!(matches!(parse_sse_transcript(no_blank), Err(EngineError::BadResponse(_))));
        let bad_json = "data: {not json}\n\n";
        assert!(matches!(parse_sse_transcript(bad_json), Err(EngineError::BadResponse(_))));
        let duplicate = format!("{done_only}{done_only}");
        assert!(matches!(parse_sse_transcript(&duplicate), Err(EngineError::BadResponse(_))));
    }

    #[test]
    fn chunked_decoder_handles_partial_and_complete() {
        assert_eq!(decode_chunked_lenient(b"4\r\nWiki\r\n5\r\npedia\r\n0\r\n\r\n").unwrap(), b"Wikipedia");
        assert_eq!(decode_chunked_lenient(b"4\r\nWi"), None);
        assert!(decode_chunked_strict(b"4\r\nWiki\r\n5\r\npedia\r\n0\r\n").unwrap().is_none());
        // 4 字节块数据就是 "WiXX"，后面紧跟 CRLF 与终止块，是合法帧。
        assert_eq!(
            decode_chunked_strict(b"4\r\nWiXX\r\n0\r\n\r\n").unwrap().unwrap(),
            b"WiXX".to_vec()
        );
        // 块数据后缺 CRLF 才是坏帧。
        assert!(matches!(
            decode_chunked_strict(b"4\r\nWikiX\r\n0\r\n\r\n"),
            Err(EngineError::BadResponse(_))
        ));
        assert!(matches!(
            decode_chunked_strict(b"ZZ\r\n"),
            Err(EngineError::BadResponse(_))
        ));
    }

    #[test]
    fn health_and_transcribe_against_local_fake_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            for _ in 0..2 {
                let (mut s, _) = listener.accept().unwrap();
                let mut req = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    let n = s.read(&mut buf).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    req.extend_from_slice(&buf[..n]);
                    if let Some(head_end) = find_subslice(&req, b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&req[..head_end]).to_string();
                        let cl: usize = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                        if req.len() >= head_end + 4 + cl {
                            break;
                        }
                    }
                }
                let first = String::from_utf8_lossy(&req).lines().next().unwrap_or("").to_string();
                if first.starts_with("GET /health") {
                    let body = r#"{"status":"ok","backend":"vulkan","models":2,"version":"0.9.4"}"#;
                    let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
                } else {
                    let body = r#"{"text":"模拟转写"}"#;
                    let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
                }
            }
        });
        let client = EngineClient::from_port(port).unwrap();
        let h = client.health().unwrap();
        assert!(h.is_ok());
        assert_eq!(h.backend, "vulkan");
        let req = TranscribeRequest { wav: wrap_wav_pcm16(&[0u8; 64]), model: "r2t2-asr".into(), language: "Chinese".into(), prompt: "测试".into() };
        let r = client.transcribe(&req).unwrap();
        assert_eq!(r.text, "模拟转写");
        handle.join().unwrap();
    }

    #[test]
    fn unreachable_port_is_reported() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let client = EngineClient::from_port(port).unwrap();
        assert!(matches!(client.health(), Err(EngineError::Unreachable(_))));
    }
}
