//! 本地存储：数据根解析、配置读写（原子替换 + 损坏件隔离）、历史 SQLite 表。
//!
//! 本次实现只依赖 `serde`/`chrono`；历史库通过系统 `winsqlite3.dll` 的薄封装（Windows）
//! 或调用方传入的 SQL 执行器访问，避免引入重型 bundled SQLite 编译依赖。

use chrono::{Local, Utc};
use hlz_types::Settings;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("storage io error: {0}")]
    Io(#[from] io::Error),
    #[error("storage json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported platform")]
    Unsupported,
    /// 配置文件内容损坏（无法解析为 JSON）：只读检查直接返回，不移动原文件。
    #[error("config corrupt: {0}")]
    ConfigCorrupt(String),
    /// 配置文件 JSON 合法但字段类型/取值与当前契约不兼容。
    #[error("config incompatible: {0}")]
    ConfigIncompatible(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataMode {
    /// 默认：%LOCALAPPDATA%\Raper-B-Typer
    LocalAppData,
    /// 便携：exe 同级 userdata
    Portable,
    /// 测试/显式覆盖：HLZ_DATA_DIR
    Override,
}


/// 允许在 Git Bash / MSYS 中把 `HLZ_DATA_DIR` / `HLZ_MODELS_DIR` 写成 `/c/Users/...` 形式；
/// Windows 的 `Path` 本身不认这种前缀，会在当前盘根下找 `\c\...`。
fn normalize_override_dir(raw: &std::ffi::OsStr) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(text) = raw.to_str() {
            let bytes = text.as_bytes();
            if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b'/' {
                let mut out = String::with_capacity(text.len());
                out.push((bytes[1] as char).to_ascii_uppercase());
                out.push(':');
                out.push_str(&text[2..].replace('/', "\\"));
                return PathBuf::from(out);
            }
        }
    }
    PathBuf::from(raw)
}

#[derive(Debug, Clone)]
pub struct DataPaths {
    pub root: PathBuf,
    pub models: PathBuf,
    pub mode: DataMode,
}

impl DataPaths {
    /// 解析数据根：`HLZ_DATA_DIR` > 便携标记 > `%LOCALAPPDATA%\Raper-B-Typer`。
    #[must_use]
    pub fn discover(env_local_app_data: Option<&Path>, exe_dir: Option<&Path>) -> Self {
        if let Some(dir) = std::env::var_os("HLZ_DATA_DIR").filter(|v| !v.is_empty()) {
            let root = normalize_override_dir(&dir);
            return Self::from_root(root, DataMode::Override);
        }
        if let Some(exe) = exe_dir {
            if exe.join("portable.flag").exists() || std::env::var("HB_PORTABLE").ok().as_deref() == Some("1") {
                return Self::from_root(exe.join("userdata"), DataMode::Portable);
            }
        }
        let base = env_local_app_data
            .map(Path::to_path_buf)
            .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        Self::from_root(base.join("Raper-B-Typer"), DataMode::LocalAppData)
    }

    #[must_use]
    pub fn from_root(root: PathBuf, mode: DataMode) -> Self {
        let models = std::env::var_os("HLZ_MODELS_DIR")
            .filter(|v| !v.is_empty())
            .map(|v| normalize_override_dir(&v))
            .unwrap_or_else(|| root.join("models"));
        Self { root, models, mode }
    }

    #[must_use]
    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.json")
    }

    #[must_use]
    pub fn history_db(&self) -> PathBuf {
        self.root.join("history.db")
    }

    #[must_use]
    pub fn hotwords_file(&self) -> PathBuf {
        self.root.join("hotwords.txt")
    }

    #[must_use]
    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    #[must_use]
    pub fn server_json(&self) -> PathBuf {
        self.root.join("server.json")
    }

    #[must_use]
    pub fn tmp_dir(&self) -> PathBuf {
        self.root.join("tmp")
    }
}

/// 加载结果：配置 + 是否新建 + 需要展示给用户的告警。
#[derive(Debug, Clone)]
pub struct LoadedSettings {
    pub settings: Settings,
    pub created_default: bool,
    pub warnings: Vec<String>,
}


/// 只读读取 config.json；兼容旧版扁平字段与 `{"config": {...}}` 包装。
///
/// 文件缺失时返回出厂默认值（不落盘）。文件损坏或字段不兼容时返回错误，
/// **不移动、不备份、不改写任何文件**；需要隔离损坏件时由调用方显式调用
/// [`repair_corrupt_settings`]。
pub fn load_settings(path: &Path) -> Result<LoadedSettings, StorageError> {
    if !path.exists() {
        let (s, w) = Settings::default().sanitized();
        return Ok(LoadedSettings { settings: s, created_default: true, warnings: w });
    }
    let bytes = fs::read(path)?;
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| StorageError::ConfigCorrupt(e.to_string()))?;
    let inner = value.get("config").cloned().unwrap_or(value);
    if !inner.is_object() {
        return Err(StorageError::ConfigIncompatible("顶层不是 JSON 对象".into()));
    }
    let parsed: Settings = serde_json::from_value(inner)
        .map_err(|e| StorageError::ConfigIncompatible(e.to_string()))?;
    let (s, warnings) = unwrap_envelope_extra(parsed);
    Ok(LoadedSettings { settings: s, created_default: false, warnings })
}

/// 显式修复：把损坏或不兼容的配置改名隔离（`.corrupt-<时间戳>`），返回备份路径。
/// 仅在调用方明确选择修复时执行；诊断命令不会调用它。
pub fn repair_corrupt_settings(path: &Path) -> Result<PathBuf, StorageError> {
    quarantine_corrupt(path)
}

fn unwrap_envelope_extra(s: Settings) -> (Settings, Vec<String>) {
    // 旧版 `{"config": {...}}` 中 config 之外的顶层键忽略；Settings 已通过 flatten 保留。
    s.sanitized()
}

fn quarantine_corrupt(path: &Path) -> Result<PathBuf, StorageError> {
    let stamp = Utc::now().format("%Y%m%d-%H%M%S");
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("config.json");
    let backup = path.with_file_name(format!("{file_name}.corrupt-{stamp}"));
    fs::rename(path, &backup)?;
    Ok(backup)
}

/// 原子保存配置：先读旧文件原文作为基底（保留未知顶层键与 `mute` 等嵌套未知子键），
/// 只覆盖已知字段；写唯一临时文件并 sync，备份失败则中止提交，最后替换目标。
pub fn save_settings(path: &Path, settings: &Settings) -> Result<(), StorageError> {
    let (clean, _) = settings.clone().sanitized();
    let incoming = serde_json::to_value(&clean)?;
    let merged = if path.exists() {
        match fs::read(path).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) {
            Some(mut base) if base.is_object() => {
                if base.get("config").is_some_and(serde_json::Value::is_object) {
                    let inner = base.get_mut("config").expect("checked object");
                    merge_objects(inner, &incoming);
                } else {
                    merge_objects(&mut base, &incoming);
                }
                base
            }
            _ => incoming,
        }
    } else {
        incoming
    };
    let json = serde_json::to_vec_pretty(&merged)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_file_name(format!(
        ".{}.tmp-{}-{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("config"),
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    {
        use std::io::Write;
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&json)?;
        f.sync_all()?;
    }
    if path.exists() {
        let backup = backup_path(path);
        // 备份失败则中止提交：删除本次临时文件，旧文件保持原样。
        if let Err(e) = fs::copy(path, &backup) {
            let _ = fs::remove_file(&tmp);
            return Err(StorageError::Io(e));
        }
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(StorageError::Io(e));
    }
    Ok(())
}

/// 递归合并对象：双方都是对象时逐键合并（子对象递归），否则以 `incoming` 覆盖。
/// 旧文件中不在 `incoming` 里的键原样保留。
fn merge_objects(base: &mut serde_json::Value, incoming: &serde_json::Value) {
    let (Some(base_map), Some(in_map)) = (base.as_object_mut(), incoming.as_object()) else {
        *base = incoming.clone();
        return;
    };
    for (key, val) in in_map {
        match (base_map.get_mut(key), val) {
            (Some(existing), serde_json::Value::Object(_))
                if existing.is_object() =>
            {
                merge_objects(existing, val);
            }
            _ => {
                base_map.insert(key.clone(), val.clone());
            }
        }
    }
}

fn backup_path(path: &Path) -> PathBuf {
    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("config");
    let candidate = path.with_file_name(format!("{name}.bak-{stamp}"));
    if !candidate.exists() {
        return candidate;
    }
    path.with_file_name(format!("{name}.bak-{stamp}-{}", Utc::now().timestamp_nanos_opt().unwrap_or(0)))
}

/// 写像素级热词文件（每行一个，去空白；上限 40 条）。
pub fn load_hotwords(path: &Path) -> Result<Vec<String>, StorageError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(path)?;
    Ok(normalize_hotwords(raw.lines()))
}

#[must_use]
pub fn normalize_hotwords<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    lines
        .into_iter()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(40)
        .map(String::from)
        .collect()
}

pub fn save_hotwords(path: &Path, lines: &[String]) -> Result<(), StorageError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let body = normalize_hotwords(lines.iter().map(String::as_str)).join("\n");
    let tmp = path.with_extension("txt.tmp");
    fs::write(&tmp, body)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

/// 历史记录行（与旧 `history.db.entries` 结构一致）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    pub ts: String,
    pub text: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub ms: i64,
    #[serde(default)]
    pub chars: i64,
}

impl HistoryEntry {
    #[must_use]
    pub fn new_now(text: &str, mode: &str, ms: i64) -> Self {
        let chars = text.chars().count() as i64;
        Self {
            id: None,
            ts: localized_now_iso(),
            text: text.to_string(),
            mode: mode.to_string(),
            ms,
            chars,
        }
    }
}

#[must_use]
pub fn localized_now_iso() -> String {
    Local::now().format("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string()
}

/// 按保留期算出过期分界点（本地时间 ISO 文本，与 `ts` 字段同格式）。
/// `permanent` 或未知值返回 None（不清理）。
pub fn retention_cutoff(keep: &str) -> Option<String> {
    let ms: i64 = match keep {
        "30d" => 30 * 86_400_000,
        "7d" => 7 * 86_400_000,
        "24h" => 86_400_000,
        _ => return None,
    };
    Some((Local::now() - chrono::Duration::milliseconds(ms)).format("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string())
}

/// 旧 `history.jsonl` 导入的内存去重器：按 `ts + text` 做幂等判断。
#[derive(Debug, Default)]
pub struct ImportPlan {
    seen: std::collections::HashSet<String>,
    pub to_insert: Vec<HistoryEntry>,
    pub skipped: usize,
    pub invalid_lines: usize,
}

impl ImportPlan {
    #[must_use]
    pub fn build(existing: &[HistoryEntry], jsonl: &str) -> Self {
        let mut plan = Self::default();
        for e in existing {
            plan.seen.insert(format!("{}\u{1f}{}", e.ts, e.text));
        }
        for line in jsonl.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            match serde_json::from_str::<HistoryEntry>(line) {
                Ok(mut e) => {
                    e.id = None;
                    if e.mode.is_empty() {
                        e.mode = "dictate".into();
                    }
                    if e.chars == 0 {
                        e.chars = e.text.chars().count() as i64;
                    }
                    let key = format!("{}\u{1f}{}", e.ts, e.text);
                    if plan.seen.insert(key) {
                        plan.to_insert.push(e);
                    } else {
                        plan.skipped += 1;
                    }
                }
                Err(_) => plan.invalid_lines += 1,
            }
        }
        plan
    }
}

/// 决定日志/临时目录等运行期目录的创建；失败直接返回错误不吞掉。
pub fn ensure_runtime_dirs(paths: &DataPaths) -> Result<(), StorageError> {
    fs::create_dir_all(&paths.root)?;
    fs::create_dir_all(paths.tmp_dir())?;
    fs::create_dir_all(paths.logs_dir())?;
    Ok(())
}

/// 使用系统自带的 `winsqlite3.dll` 读写历史表（运行时动态加载，不依赖导入库）。
#[cfg(windows)]
pub use winsqlite::HistoryDb;

#[cfg(windows)]
pub mod winsqlite {
    use super::{HistoryEntry, StorageError};
    use std::ffi::{c_char, c_int, c_void, CString, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use std::sync::{Mutex, OnceLock};

    type Sqlite3Ptr = *mut c_void;
    type ExecCallback = Option<unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int>;

    type FnOpen = unsafe extern "system" fn(*const c_char, *mut Sqlite3Ptr) -> c_int;
    type FnClose = unsafe extern "system" fn(Sqlite3Ptr) -> c_int;
    type FnErrmsg = unsafe extern "system" fn(Sqlite3Ptr) -> *const c_char;
    type FnExec = unsafe extern "system" fn(Sqlite3Ptr, *const c_char, ExecCallback, *mut c_void, *mut *mut c_char) -> c_int;
    type FnFree = unsafe extern "system" fn(*mut c_void);
    type FnBusy = unsafe extern "system" fn(Sqlite3Ptr, c_int) -> c_int;
    type FnPrepare = unsafe extern "system" fn(Sqlite3Ptr, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int;
    type FnBindText = unsafe extern "system" fn(*mut c_void, c_int, *const c_char, c_int, isize) -> c_int;
    type FnBindInt64 = unsafe extern "system" fn(*mut c_void, c_int, i64) -> c_int;
    type FnStep = unsafe extern "system" fn(*mut c_void) -> c_int;
    type FnFinalize = unsafe extern "system" fn(*mut c_void) -> c_int;
    type FnColumnText = unsafe extern "system" fn(*mut c_void, c_int) -> *const u8;
    type FnColumnBytes = unsafe extern "system" fn(*mut c_void, c_int) -> c_int;
    type FnColumnInt64 = unsafe extern "system" fn(*mut c_void, c_int) -> i64;
    type FnLastId = unsafe extern "system" fn(Sqlite3Ptr) -> i64;
    type FnChanges = unsafe extern "system" fn(Sqlite3Ptr) -> c_int;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    struct Api {
        open: FnOpen,
        close: FnClose,
        errmsg: FnErrmsg,
        exec: FnExec,
        free: FnFree,
        busy: FnBusy,
        prepare: FnPrepare,
        bind_text: FnBindText,
        bind_int64: FnBindInt64,
        step: FnStep,
        finalize: FnFinalize,
        column_text: FnColumnText,
        column_bytes: FnColumnBytes,
        column_int64: FnColumnInt64,
        last_id: FnLastId,
        changes: FnChanges,
    }

    unsafe impl Send for Api {}
    unsafe impl Sync for Api {}

    const SQLITE_OK: c_int = 0;
    const SQLITE_ROW: c_int = 100;
    const SQLITE_DONE: c_int = 101;
    const SQLITE_TRANSIENT: isize = -1;

    fn api() -> Result<&'static Api, StorageError> {
        static API: OnceLock<Result<Api, String>> = OnceLock::new();
        let res = API.get_or_init(|| unsafe {
            let wide: Vec<u16> = OsStr::new("winsqlite3.dll").encode_wide().chain(std::iter::once(0)).collect();
            let module = LoadLibraryW(wide.as_ptr());
            if module.is_null() {
                return Err("cannot load winsqlite3.dll".to_string());
            }
            macro_rules! sym {
                ($name:literal, $ty:ty) => {{
                    let p = GetProcAddress(module, concat!($name, "\0").as_ptr() as *const c_char);
                    if p.is_null() {
                        return Err(format!("missing sqlite symbol {}", $name));
                    }
                    std::mem::transmute::<*mut c_void, $ty>(p)
                }};
            }
            Ok(Api {
                open: sym!("sqlite3_open", FnOpen),
                close: sym!("sqlite3_close", FnClose),
                errmsg: sym!("sqlite3_errmsg", FnErrmsg),
                exec: sym!("sqlite3_exec", FnExec),
                free: sym!("sqlite3_free", FnFree),
                busy: sym!("sqlite3_busy_timeout", FnBusy),
                prepare: sym!("sqlite3_prepare_v2", FnPrepare),
                bind_text: sym!("sqlite3_bind_text", FnBindText),
                bind_int64: sym!("sqlite3_bind_int64", FnBindInt64),
                step: sym!("sqlite3_step", FnStep),
                finalize: sym!("sqlite3_finalize", FnFinalize),
                column_text: sym!("sqlite3_column_text", FnColumnText),
                column_bytes: sym!("sqlite3_column_bytes", FnColumnBytes),
                column_int64: sym!("sqlite3_column_int64", FnColumnInt64),
                last_id: sym!("sqlite3_last_insert_rowid", FnLastId),
                changes: sym!("sqlite3_changes", FnChanges),
            })
        });
        res.as_ref().map_err(|e| StorageError::Io(std::io::Error::other(e.clone())))
    }

    pub struct HistoryDb {
        db: Mutex<Sqlite3Ptr>,
        api: &'static Api,
    }

    unsafe impl Send for HistoryDb {}
    unsafe impl Sync for HistoryDb {}

    fn cstring(s: &str) -> Result<CString, StorageError> {
        CString::new(s).map_err(|_| StorageError::Io(std::io::Error::new(std::io::ErrorKind::InvalidInput, "nul byte in string")))
    }

    impl HistoryDb {
        pub fn open(path: &std::path::Path) -> Result<Self, StorageError> {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let api = api()?;
            let cs = cstring(&path.to_string_lossy())?;
            let mut db: Sqlite3Ptr = ptr::null_mut();
            let rc = unsafe { (api.open)(cs.as_ptr(), &mut db) };
            if rc != SQLITE_OK {
                let msg = unsafe { errmsg(api, db) };
                if !db.is_null() {
                    unsafe { (api.close)(db) };
                }
                return Err(StorageError::Io(std::io::Error::other(msg)));
            }
            unsafe { (api.busy)(db, 3000) };
            let this = Self { db: Mutex::new(db), api };
            // 新库与旧库统一显式启用 WAL，并回读确认；不支持的存储介质直接报错，
            // 避免"以为开了 WAL 实际没有"。
            this.exec("PRAGMA journal_mode=WAL;")?;
            match this.query_text("PRAGMA journal_mode;")?.to_ascii_lowercase().as_str() {
                "wal" => {}
                other => {
                    return Err(StorageError::Io(std::io::Error::other(format!(
                        "sqlite journal_mode is '{other}', expected 'wal'"
                    ))));
                }
            }
            this.exec(
                "CREATE TABLE IF NOT EXISTS entries (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    ts TEXT NOT NULL,
                    text TEXT NOT NULL,
                    mode TEXT DEFAULT '',
                    ms INTEGER DEFAULT 0,
                    chars INTEGER DEFAULT 0
                );
                CREATE INDEX IF NOT EXISTS idx_entries_ts ON entries(ts);
                CREATE TABLE IF NOT EXISTS delivered_sessions (
                    session_id TEXT PRIMARY KEY,
                    history_id INTEGER NOT NULL,
                    state TEXT NOT NULL,
                    ts TEXT NOT NULL
                );",
            )?;
            Ok(this)
        }

        /// 当前日志模式（小写），用于验收 WAL 是否真正生效。
        pub fn journal_mode(&self) -> Result<String, StorageError> {
            Ok(self.query_text("PRAGMA journal_mode;")?.to_ascii_lowercase())
        }

        fn query_text(&self, sql: &str) -> Result<String, StorageError> {
            let db = self.db.lock().map_err(|_| StorageError::Io(std::io::Error::other("sqlite mutex poisoned")))?;
            let cs = cstring(sql)?;
            let api = self.api;
            unsafe {
                let mut stmt: *mut c_void = ptr::null_mut();
                if (api.prepare)(*db, cs.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                let rc = (api.step)(stmt);
                let value = if rc == SQLITE_ROW { col_text(api, stmt, 0) } else { String::new() };
                (api.finalize)(stmt);
                if rc != SQLITE_ROW && rc != SQLITE_DONE {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                Ok(value)
            }
        }

        /// 执行一条或多条 SQL（供事务控制、维护与测试使用）。
        pub fn exec(&self, sql: &str) -> Result<(), StorageError> {
            let db = self.db.lock().map_err(|_| StorageError::Io(std::io::Error::other("sqlite mutex poisoned")))?;
            let cs = cstring(sql)?;
            let mut err: *mut c_char = ptr::null_mut();
            let rc = unsafe { (self.api.exec)(*db, cs.as_ptr(), None, ptr::null_mut(), &mut err) };
            if rc != SQLITE_OK {
                let msg = if err.is_null() {
                    format!("sqlite exec rc={rc}")
                } else {
                    let m = unsafe { std::ffi::CStr::from_ptr(err).to_string_lossy().into_owned() };
                    unsafe { (self.api.free)(err.cast()) };
                    m
                };
                return Err(StorageError::Io(std::io::Error::other(msg)));
            }
            Ok(())
        }

        pub fn insert(&self, entry: &HistoryEntry) -> Result<i64, StorageError> {
            let db = self.db.lock().map_err(|_| StorageError::Io(std::io::Error::other("sqlite mutex poisoned")))?;
            let sql = cstring("INSERT INTO entries(ts,text,mode,ms,chars) VALUES(?1,?2,?3,?4,?5)")?;
            let ts = cstring(&entry.ts)?;
            let text = cstring(&entry.text)?;
            let mode = cstring(&entry.mode)?;
            let api = self.api;
            unsafe {
                let mut stmt: *mut c_void = ptr::null_mut();
                if (api.prepare)(*db, sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                let binds = [
                    (api.bind_text)(stmt, 1, ts.as_ptr(), ts.as_bytes().len() as c_int, SQLITE_TRANSIENT),
                    (api.bind_text)(stmt, 2, text.as_ptr(), text.as_bytes().len() as c_int, SQLITE_TRANSIENT),
                    (api.bind_text)(stmt, 3, mode.as_ptr(), mode.as_bytes().len() as c_int, SQLITE_TRANSIENT),
                    (api.bind_int64)(stmt, 4, entry.ms),
                    (api.bind_int64)(stmt, 5, entry.chars),
                ];
                if let Some(bad) = binds.iter().position(|rc| *rc != SQLITE_OK) {
                    let msg = errmsg(api, *db);
                    (api.finalize)(stmt);
                    return Err(StorageError::Io(std::io::Error::other(format!("bind #{} failed: {msg}", bad + 1))));
                }
                let rc = (api.step)(stmt);
                (api.finalize)(stmt);
                if rc != SQLITE_DONE {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                Ok((api.last_id)(*db))
            }
        }

        /// 记录一次"会话已入库"的持久台账；同一 `session_id` 重复写入返回 false。
        /// 用于进程重启或重试时避免同一轮录音重复写入历史。
        pub fn record_session_once(&self, session_id: &str, history_id: i64, state: &str) -> Result<bool, StorageError> {
            let db = self.db.lock().map_err(|_| StorageError::Io(std::io::Error::other("sqlite mutex poisoned")))?;
            let sql = cstring("INSERT OR IGNORE INTO delivered_sessions(session_id,history_id,state,ts) VALUES(?1,?2,?3,?4)")?;
            let sid = cstring(session_id)?;
            let state_c = cstring(state)?;
            let ts = cstring(&super::localized_now_iso())?;
            let api = self.api;
            unsafe {
                let mut stmt: *mut c_void = ptr::null_mut();
                if (api.prepare)(*db, sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                let binds = [
                    (api.bind_text)(stmt, 1, sid.as_ptr(), sid.as_bytes().len() as c_int, SQLITE_TRANSIENT),
                    (api.bind_int64)(stmt, 2, history_id),
                    (api.bind_text)(stmt, 3, state_c.as_ptr(), state_c.as_bytes().len() as c_int, SQLITE_TRANSIENT),
                    (api.bind_text)(stmt, 4, ts.as_ptr(), ts.as_bytes().len() as c_int, SQLITE_TRANSIENT),
                ];
                if let Some(bad) = binds.iter().position(|rc| *rc != SQLITE_OK) {
                    let msg = errmsg(api, *db);
                    (api.finalize)(stmt);
                    return Err(StorageError::Io(std::io::Error::other(format!("bind #{} failed: {msg}", bad + 1))));
                }
                let rc = (api.step)(stmt);
                (api.finalize)(stmt);
                if rc != SQLITE_DONE {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                Ok((api.changes)(*db) > 0)
            }
        }

        fn exec_on(&self, conn: Sqlite3Ptr, sql: &str) -> Result<(), StorageError> {
            let cs = cstring(sql)?;
            let mut err: *mut c_char = ptr::null_mut();
            let rc = unsafe { (self.api.exec)(conn, cs.as_ptr(), None, ptr::null_mut(), &mut err) };
            if rc != SQLITE_OK {
                let msg = if err.is_null() {
                    format!("sqlite exec rc={rc}")
                } else {
                    let m = unsafe { std::ffi::CStr::from_ptr(err).to_string_lossy().into_owned() };
                    unsafe { (self.api.free)(err.cast()) };
                    m
                };
                return Err(StorageError::Io(std::io::Error::other(msg)));
            }
            Ok(())
        }

        /// 以持久 `session_id` 为幂等键写入一条历史：同一会话已有记录时不重复插入并返回 `None`；
        /// 条目与"已识别"状态在同一个 BEGIN IMMEDIATE 事务里提交，失败整体回滚。
        /// 调用方需保证同一时刻只有一个写入者持有本连接。
        pub fn insert_for_session(&self, session_id: &str, entry: &HistoryEntry) -> Result<Option<i64>, StorageError> {
            let guard = self.db.lock().map_err(|_| StorageError::Io(std::io::Error::other("sqlite mutex poisoned")))?;
            let conn = *guard;
            let api = self.api;
            self.exec_on(conn, "BEGIN IMMEDIATE;")?;
            let outcome: Result<Option<i64>, StorageError> = (|| {
                unsafe {
                    // 1) 该会话是否已写入过？
                    let sel = cstring("SELECT 1 FROM delivered_sessions WHERE session_id=?1")?;
                    let sid = cstring(session_id)?;
                    let mut stmt: *mut c_void = ptr::null_mut();
                    if (api.prepare)(conn, sel.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                        return Err(StorageError::Io(std::io::Error::other(errmsg(api, conn))));
                    }
                    let brc = (api.bind_text)(stmt, 1, sid.as_ptr(), sid.as_bytes().len() as c_int, SQLITE_TRANSIENT);
                    let rc = if brc == SQLITE_OK { (api.step)(stmt) } else { brc };
                    (api.finalize)(stmt);
                    if rc == SQLITE_ROW {
                        return Ok(None);
                    }
                    if rc != SQLITE_DONE {
                        return Err(StorageError::Io(std::io::Error::other(errmsg(api, conn))));
                    }
                    // 2) 写入历史条目。
                    let ins = cstring("INSERT INTO entries(ts,text,mode,ms,chars) VALUES(?1,?2,?3,?4,?5)")?;
                    let ts = cstring(&entry.ts)?;
                    let text = cstring(&entry.text)?;
                    let mode = cstring(&entry.mode)?;
                    let mut stmt: *mut c_void = ptr::null_mut();
                    if (api.prepare)(conn, ins.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                        return Err(StorageError::Io(std::io::Error::other(errmsg(api, conn))));
                    }
                    let binds = [
                        (api.bind_text)(stmt, 1, ts.as_ptr(), ts.as_bytes().len() as c_int, SQLITE_TRANSIENT),
                        (api.bind_text)(stmt, 2, text.as_ptr(), text.as_bytes().len() as c_int, SQLITE_TRANSIENT),
                        (api.bind_text)(stmt, 3, mode.as_ptr(), mode.as_bytes().len() as c_int, SQLITE_TRANSIENT),
                        (api.bind_int64)(stmt, 4, entry.ms),
                        (api.bind_int64)(stmt, 5, entry.chars),
                    ];
                    if let Some(bad) = binds.iter().position(|rc| *rc != SQLITE_OK) {
                        let msg = errmsg(api, conn);
                        (api.finalize)(stmt);
                        return Err(StorageError::Io(std::io::Error::other(format!("bind #{} failed: {msg}", bad + 1))));
                    }
                    let rc = (api.step)(stmt);
                    (api.finalize)(stmt);
                    if rc != SQLITE_DONE {
                        return Err(StorageError::Io(std::io::Error::other(errmsg(api, conn))));
                    }
                    let history_id = (api.last_id)(conn);
                    // 3) 同步登记会话台账（state=recognized）。
                    let mark = cstring("INSERT INTO delivered_sessions(session_id,history_id,state,ts) VALUES(?1,?2,'recognized',?3)")?;
                    let ts_now = cstring(&super::localized_now_iso())?;
                    let mut stmt: *mut c_void = ptr::null_mut();
                    if (api.prepare)(conn, mark.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                        return Err(StorageError::Io(std::io::Error::other(errmsg(api, conn))));
                    }
                    let b1 = (api.bind_text)(stmt, 1, sid.as_ptr(), sid.as_bytes().len() as c_int, SQLITE_TRANSIENT);
                    let b2 = (api.bind_int64)(stmt, 2, history_id);
                    let b3 = (api.bind_text)(stmt, 3, ts_now.as_ptr(), ts_now.as_bytes().len() as c_int, SQLITE_TRANSIENT);
                    if b1 != SQLITE_OK || b2 != SQLITE_OK || b3 != SQLITE_OK {
                        let msg = errmsg(api, conn);
                        (api.finalize)(stmt);
                        return Err(StorageError::Io(std::io::Error::other(msg)));
                    }
                    let rc = (api.step)(stmt);
                    (api.finalize)(stmt);
                    if rc != SQLITE_DONE {
                        return Err(StorageError::Io(std::io::Error::other(errmsg(api, conn))));
                    }
                    Ok(Some(history_id))
                }
            })();
            match outcome {
                Ok(v) => {
                    self.exec_on(conn, "COMMIT;")?;
                    Ok(v)
                }
                Err(e) => {
                    let _ = self.exec_on(conn, "ROLLBACK;");
                    Err(e)
                }
            }
        }

        /// 更新某会话的投递状态（dispatched / failed / unknown / cancelled 等），不影响已写入的历史正文。
        pub fn set_session_state(&self, session_id: &str, state: &str) -> Result<bool, StorageError> {
            let db = self.db.lock().map_err(|_| StorageError::Io(std::io::Error::other("sqlite mutex poisoned")))?;
            let sql = cstring("UPDATE delivered_sessions SET state=?1, ts=?2 WHERE session_id=?3")?;
            let state_c = cstring(state)?;
            let sid = cstring(session_id)?;
            let ts = cstring(&super::localized_now_iso())?;
            let api = self.api;
            unsafe {
                let mut stmt: *mut c_void = ptr::null_mut();
                if (api.prepare)(*db, sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                let binds = [
                    (api.bind_text)(stmt, 1, state_c.as_ptr(), state_c.as_bytes().len() as c_int, SQLITE_TRANSIENT),
                    (api.bind_text)(stmt, 2, ts.as_ptr(), ts.as_bytes().len() as c_int, SQLITE_TRANSIENT),
                    (api.bind_text)(stmt, 3, sid.as_ptr(), sid.as_bytes().len() as c_int, SQLITE_TRANSIENT),
                ];
                if binds.iter().any(|rc| *rc != SQLITE_OK) {
                    let msg = errmsg(api, *db);
                    (api.finalize)(stmt);
                    return Err(StorageError::Io(std::io::Error::other(msg)));
                }
                let rc = (api.step)(stmt);
                (api.finalize)(stmt);
                if rc != SQLITE_DONE {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                Ok((api.changes)(*db) > 0)
            }
        }

        pub fn recent(&self, limit: i64) -> Result<Vec<HistoryEntry>, StorageError> {
            let db = self.db.lock().map_err(|_| StorageError::Io(std::io::Error::other("sqlite mutex poisoned")))?;
            let sql = cstring("SELECT id,ts,text,mode,ms,chars FROM entries ORDER BY id DESC LIMIT ?1")?;
            let api = self.api;
            unsafe {
                let mut stmt: *mut c_void = ptr::null_mut();
                if (api.prepare)(*db, sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                (api.bind_int64)(stmt, 1, limit);
                let mut rows = Vec::new();
                loop {
                    let rc = (api.step)(stmt);
                    if rc == SQLITE_ROW {
                        rows.push(HistoryEntry {
                            id: Some((api.column_int64)(stmt, 0)),
                            ts: col_text(api, stmt, 1),
                            text: col_text(api, stmt, 2),
                            mode: col_text(api, stmt, 3),
                            ms: (api.column_int64)(stmt, 4),
                            chars: (api.column_int64)(stmt, 5),
                        });
                    } else if rc == SQLITE_DONE {
                        break;
                    } else {
                        let msg = errmsg(api, *db);
                        (api.finalize)(stmt);
                        return Err(StorageError::Io(std::io::Error::other(msg)));
                    }
                }
                (api.finalize)(stmt);
                Ok(rows)
            }
        }

        pub fn delete(&self, id: i64) -> Result<bool, StorageError> {
            let db = self.db.lock().map_err(|_| StorageError::Io(std::io::Error::other("sqlite mutex poisoned")))?;
            let sql = cstring("DELETE FROM entries WHERE id=?1")?;
            let api = self.api;
            unsafe {
                let mut stmt: *mut c_void = ptr::null_mut();
                if (api.prepare)(*db, sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                (api.bind_int64)(stmt, 1, id);
                let rc = (api.step)(stmt);
                (api.finalize)(stmt);
                if rc != SQLITE_DONE {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                Ok((api.changes)(*db) > 0)
            }
        }

        /// 删除 ts 早于 cutoff 的条目（ts 是本地时间 ISO 文本，同一格式下按字符串比较），
        /// 返回实际删除条数。
        pub fn prune_older_than(&self, cutoff: &str) -> Result<i64, StorageError> {
            let db = self.db.lock().map_err(|_| StorageError::Io(std::io::Error::other("sqlite mutex poisoned")))?;
            let sql = cstring("DELETE FROM entries WHERE ts < ?1")?;
            let api = self.api;
            unsafe {
                let mut stmt: *mut c_void = ptr::null_mut();
                if (api.prepare)(*db, sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                (api.bind_text)(stmt, 1, cutoff.as_ptr() as *const i8, cutoff.len() as c_int, SQLITE_TRANSIENT);
                let rc = (api.step)(stmt);
                (api.finalize)(stmt);
                if rc != SQLITE_DONE {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                Ok(i64::from((api.changes)(*db)).max(0))
            }
        }

        /// 清空全部历史记录，返回实际删除条数（sqlite3_changes，不再先 count 后删）。
        pub fn clear(&self) -> Result<i64, StorageError> {
            let db = self.db.lock().map_err(|_| StorageError::Io(std::io::Error::other("sqlite mutex poisoned")))?;
            let api = self.api;
            unsafe {
                let del_sql = cstring("DELETE FROM entries")?;
                let mut stmt: *mut c_void = ptr::null_mut();
                if (api.prepare)(*db, del_sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                let rc = (api.step)(stmt);
                (api.finalize)(stmt);
                if rc != SQLITE_DONE {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                Ok(i64::from((api.changes)(*db)).max(0))
            }
        }

        pub fn count(&self) -> Result<i64, StorageError> {
            let db = self.db.lock().map_err(|_| StorageError::Io(std::io::Error::other("sqlite mutex poisoned")))?;
            let sql = cstring("SELECT COUNT(*) FROM entries")?;
            let api = self.api;
            unsafe {
                let mut stmt: *mut c_void = ptr::null_mut();
                if (api.prepare)(*db, sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                let rc = (api.step)(stmt);
                let n = if rc == SQLITE_ROW { (api.column_int64)(stmt, 0) } else { 0 };
                (api.finalize)(stmt);
                if rc != SQLITE_ROW {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                Ok(n)
            }
        }

        /// 按 id 倒序分页读取历史（设置界面「历史」页用）。
        pub fn recent_page(&self, limit: i64, offset: i64) -> Result<Vec<HistoryEntry>, StorageError> {
            let db = self.db.lock().map_err(|_| StorageError::Io(std::io::Error::other("sqlite mutex poisoned")))?;
            let sql = cstring("SELECT id,ts,text,mode,ms,chars FROM entries ORDER BY id DESC LIMIT ?1 OFFSET ?2")?;
            let api = self.api;
            unsafe {
                let mut stmt: *mut c_void = ptr::null_mut();
                if (api.prepare)(*db, sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                (api.bind_int64)(stmt, 1, limit.max(0));
                (api.bind_int64)(stmt, 2, offset.max(0));
                let mut rows = Vec::new();
                loop {
                    let rc = (api.step)(stmt);
                    if rc == SQLITE_ROW {
                        rows.push(HistoryEntry {
                            id: Some((api.column_int64)(stmt, 0)),
                            ts: col_text(api, stmt, 1),
                            text: col_text(api, stmt, 2),
                            mode: col_text(api, stmt, 3),
                            ms: (api.column_int64)(stmt, 4),
                            chars: (api.column_int64)(stmt, 5),
                        });
                    } else if rc == SQLITE_DONE {
                        break;
                    } else {
                        let msg = errmsg(api, *db);
                        (api.finalize)(stmt);
                        return Err(StorageError::Io(std::io::Error::other(msg)));
                    }
                }
                (api.finalize)(stmt);
                Ok(rows)
            }
        }

        /// 按本地日期聚合输入量（「使用情况」页用）：返回 (日期 YYYY-MM-DD, 条数, 字数, 毫秒)。
        pub fn daily_stats(&self) -> Result<Vec<(String, i64, i64, i64)>, StorageError> {
            let db = self.db.lock().map_err(|_| StorageError::Io(std::io::Error::other("sqlite mutex poisoned")))?;
            let sql = cstring(
                "SELECT substr(ts,1,10) AS d, COUNT(*), COALESCE(SUM(chars),0), COALESCE(SUM(ms),0) \
                 FROM entries GROUP BY d ORDER BY d",
            )?;
            let api = self.api;
            unsafe {
                let mut stmt: *mut c_void = ptr::null_mut();
                if (api.prepare)(*db, sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) != SQLITE_OK {
                    return Err(StorageError::Io(std::io::Error::other(errmsg(api, *db))));
                }
                let mut out = Vec::new();
                loop {
                    let rc = (api.step)(stmt);
                    if rc == SQLITE_ROW {
                        out.push((
                            col_text(api, stmt, 0),
                            (api.column_int64)(stmt, 1),
                            (api.column_int64)(stmt, 2),
                            (api.column_int64)(stmt, 3),
                        ));
                    } else if rc == SQLITE_DONE {
                        break;
                    } else {
                        let msg = errmsg(api, *db);
                        (api.finalize)(stmt);
                        return Err(StorageError::Io(std::io::Error::other(msg)));
                    }
                }
                (api.finalize)(stmt);
                Ok(out)
            }
        }
    }

    unsafe fn errmsg(api: &Api, db: Sqlite3Ptr) -> String {
        let p = (api.errmsg)(db);
        if p.is_null() {
            "sqlite error".to_string()
        } else {
            std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }

    unsafe fn col_text(api: &Api, stmt: *mut c_void, col: c_int) -> String {
        let p = (api.column_text)(stmt, col);
        if p.is_null() {
            return String::new();
        }
        let n = (api.column_bytes)(stmt, col).max(0) as usize;
        let slice = std::slice::from_raw_parts(p, n);
        String::from_utf8_lossy(slice).into_owned()
    }

    impl Drop for HistoryDb {
        fn drop(&mut self) {
            if let Ok(db) = self.db.lock() {
                if !db.is_null() {
                    unsafe { (self.api.close)(*db) };
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        // 测试产物只落在任务目录 tmp/ 下，不写系统临时目录。
        let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        // legacy layout: <task>/src/crates/hlz-storage -> <task>/tmp ; fresh checkout: <repo>/crates/hlz-storage -> <repo>/tmp
        let task_root = match crate_dir.parent().and_then(|p| p.parent()).and_then(|p| p.file_name()) {
            Some(name) if name == "src" => crate_dir.join("../../.."),
            _ => crate_dir.join("../.."),
        };
        let task_tmp = task_root.join("tmp/cargo-test/storage");
        let dir = task_tmp.join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn paths_respect_override_and_portable() {
        let base = temp_dir("paths");
        std::env::remove_var("HLZ_DATA_DIR");
        std::env::remove_var("HB_PORTABLE");
        std::env::remove_var("HLZ_MODELS_DIR");
        let p = DataPaths::discover(Some(&base), None);
        assert_eq!(p.mode, DataMode::LocalAppData);
        assert_eq!(p.root, base.join("Raper-B-Typer"));
        assert_eq!(p.models, base.join("Raper-B-Typer").join("models"));

        fs::write(base.join("portable.flag"), "").unwrap();
        let p2 = DataPaths::discover(Some(&base), Some(&base));
        assert_eq!(p2.mode, DataMode::Portable);
        assert_eq!(p2.root, base.join("userdata"));

        std::env::set_var("HLZ_DATA_DIR", base.join("custom"));
        let p3 = DataPaths::discover(Some(&base), Some(&base));
        assert_eq!(p3.mode, DataMode::Override);
        assert_eq!(p3.root, base.join("custom"));
        std::env::remove_var("HLZ_DATA_DIR");
        fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn settings_roundtrip_and_corrupt_quarantine() {
        let dir = temp_dir("settings");
        let path = dir.join("config.json");
        let loaded = load_settings(&path).unwrap();
        assert!(loaded.created_default);
        assert_eq!(loaded.settings.hotkey, "ctrl+shift+F9");

        let mut s = loaded.settings.clone();
        s.hotkey = "rctrl".into();
        s.autostart = true;
        save_settings(&path, &s).unwrap();
        let loaded = load_settings(&path).unwrap();
        assert!(!loaded.created_default);
        assert_eq!(loaded.settings.hotkey, "rctrl");
        assert!(loaded.settings.autostart);

        // 损坏件：只读读取必须报错且原文件与目录完全不变。
        fs::write(&path, b"{not json").unwrap();
        let before: Vec<_> = fs::read_dir(&dir).unwrap().filter_map(Result::ok).map(|e| e.file_name()).collect();
        let err = load_settings(&path).unwrap_err();
        assert!(matches!(err, StorageError::ConfigCorrupt(_)), "err={err:?}");
        let after: Vec<_> = fs::read_dir(&dir).unwrap().filter_map(Result::ok).map(|e| e.file_name()).collect();
        assert_eq!(before.len(), after.len());
        assert_eq!(fs::read(&path).unwrap(), b"{not json");
        // 显式修复才隔离损坏件。
        let backup = repair_corrupt_settings(&path).unwrap();
        assert!(backup.exists());
        assert!(!path.exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn settings_type_mismatch_is_reported_as_incompatible() {
        let dir = temp_dir("incompatible");
        let path = dir.join("config.json");
        fs::write(&path, br#"{"overlay":"yes"}"#).unwrap();
        let err = load_settings(&path).unwrap_err();
        assert!(matches!(err, StorageError::ConfigIncompatible(_)), "err={err:?}");
        assert_eq!(fs::read(&path).unwrap(), br#"{"overlay":"yes"}"#);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn save_settings_preserves_unknown_outer_and_nested_fields() {
        let dir = temp_dir("merge");
        let path = dir.join("config.json");
        fs::write(
            &path,
            br#"{"config":{"hotkey":"ctrl+alt+V","custom_outer":123,"mute":{"enabled":false,"mode":"mic","custom_mute":"keep"}},"envelope_extra":"keep"}"#,
        )
        .unwrap();
        let loaded = load_settings(&path).unwrap();
        let mut s = loaded.settings.clone();
        s.hotkey = "ctrl+shift+F9".into();
        save_settings(&path, &s).unwrap();
        let raw: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(raw["config"]["hotkey"], "ctrl+shift+F9");
        assert_eq!(raw["config"]["custom_outer"], 123);
        assert_eq!(raw["config"]["mute"]["custom_mute"], "keep");
        assert_eq!(raw["envelope_extra"], "keep");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn save_after_load_keeps_unknown_fields_at_every_level() {
        let dir = temp_dir("merge-after-load");
        let path = dir.join("config.json");
        fs::write(
            &path,
            br#"{"outer_extra":1,"config":{"future_top":2,"mute":{"enabled":true,"mode":"system","future_nested":3}}}"#,
        )
        .unwrap();
        let loaded = load_settings(&path).unwrap();
        save_settings(&path, &loaded.settings).unwrap();
        let raw: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(raw["outer_extra"], 1, "信封顶层未知键应保留");
        assert_eq!(raw["config"]["future_top"], 2, "配置对象顶层未知键应保留");
        assert_eq!(raw["config"]["mute"]["future_nested"], 3, "mute 内未知键应保留");
        assert_eq!(raw["config"]["mute"]["enabled"], true);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn nested_envelope_is_accepted() {
        let dir = temp_dir("nested");
        let path = dir.join("config.json");
        fs::write(&path, br#"{"config":{"hotkey":"ctrl+alt+V","autostart":true}}"#).unwrap();
        let loaded = load_settings(&path).unwrap();
        assert_eq!(loaded.settings.hotkey, "ctrl+alt+V");
        assert!(loaded.settings.autostart);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn hotwords_are_trimmed_and_capped() {
        let lines: Vec<String> = (0..50).map(|i| format!(" word{i} ")).collect();
        let words = normalize_hotwords(lines.iter().map(String::as_str));
        assert_eq!(words.len(), 40);
        assert_eq!(words[0], "word0");
        assert_eq!(words[39], "word39");
    }

    #[test]
    fn import_plan_is_idempotent() {
        let existing = vec![HistoryEntry { id: Some(1), ts: "t1".into(), text: "你好".into(), mode: "dictate".into(), ms: 100, chars: 2 }];
        let jsonl = "{\"ts\":\"t1\",\"text\":\"你好\",\"mode\":\"dictate\",\"ms\":100,\"chars\":2}\n{\"ts\":\"t2\",\"text\":\"新的\",\"ms\":50}\nnot json\n";
        let plan = ImportPlan::build(&existing, jsonl);
        assert_eq!(plan.to_insert.len(), 1);
        assert_eq!(plan.skipped, 1);
        assert_eq!(plan.invalid_lines, 1);
        assert_eq!(plan.to_insert[0].chars, 2);
    }

    #[cfg(windows)]
    #[test]
    fn winsqlite_crud_works() {
        let dir = temp_dir("sqlite");
        let db = winsqlite::HistoryDb::open(&dir.join("history.db")).unwrap();
        assert_eq!(db.journal_mode().unwrap(), "wal");
        let id = db.insert(&HistoryEntry::new_now("测试一句", "dictate", 1200)).unwrap();
        assert!(id > 0);
        assert_eq!(db.count().unwrap(), 1);
        let rows = db.recent(10).unwrap();
        assert_eq!(rows[0].text, "测试一句");
        assert_eq!(rows[0].chars, 4);
        assert!(db.delete(id).unwrap());
        assert!(!db.delete(id).unwrap(), "删除不存在的 id 必须返回 false");
        assert_eq!(db.count().unwrap(), 0);
        assert_eq!(db.clear().unwrap(), 0, "空库清空的变更行数为 0");
        db.insert(&HistoryEntry::new_now("一", "dictate", 10)).unwrap();
        db.insert(&HistoryEntry::new_now("二", "dictate", 10)).unwrap();
        assert_eq!(db.clear().unwrap(), 2, "clear 返回实际删除条数");
        assert!(db.record_session_once("sess-1", 7, "saved").unwrap());
        assert!(!db.record_session_once("sess-1", 7, "saved").unwrap(), "同一会话只记一次");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn prune_older_than_removes_only_old_rows() {
        let dir = temp_dir("sqlite-prune");
        let db = winsqlite::HistoryDb::open(&dir.join("history.db")).unwrap();
        let mut old = HistoryEntry::new_now("旧条目", "dictate", 10);
        old.ts = "2026-01-01T08:00:00.000+08:00".to_string();
        let mut mid = HistoryEntry::new_now("中间", "dictate", 10);
        mid.ts = "2026-06-01T08:00:00.000+08:00".to_string();
        let fresh = HistoryEntry::new_now("新条目", "dictate", 10);
        db.insert(&old).unwrap();
        db.insert(&mid).unwrap();
        db.insert(&fresh).unwrap();
        // 截止点本身不算“早于”，必须保留。
        let removed = db.prune_older_than("2026-06-01T08:00:00.000+08:00").unwrap();
        assert_eq!(removed, 1);
        let rows = db.recent(10).unwrap();
        let texts: Vec<&str> = rows.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(texts.len(), 2);
        assert!(texts.contains(&"中间") && texts.contains(&"新条目"));
        assert_eq!(db.prune_older_than("2020-01-01T00:00:00.000+08:00").unwrap(), 0);
        fs::remove_dir_all(&dir).ok();
    }

    #[cfg(windows)]
    #[test]
    fn insert_for_session_is_idempotent_and_state_is_separate() {
        let dir = temp_dir("sqlite-session");
        let db = winsqlite::HistoryDb::open(&dir.join("history.db")).unwrap();
        let first = db.insert_for_session("sid-a", &HistoryEntry::new_now("第一句", "offline", 800)).unwrap();
        assert!(first.is_some());
        // 同一会话重复提交：不再新增历史。
        let dup = db.insert_for_session("sid-a", &HistoryEntry::new_now("第一句", "offline", 800)).unwrap();
        assert!(dup.is_none());
        assert_eq!(db.count().unwrap(), 1);
        // 不同会话正常写入。
        assert!(db.insert_for_session("sid-b", &HistoryEntry::new_now("第二句", "offline", 900)).unwrap().is_some());
        assert_eq!(db.count().unwrap(), 2);
        // 投递状态独立更新，不改正文也不新增行。
        assert!(db.set_session_state("sid-a", "dispatched").unwrap());
        assert!(!db.set_session_state("sid-missing", "dispatched").unwrap());
        assert_eq!(db.count().unwrap(), 2);
        fs::remove_dir_all(&dir).ok();
    }

    /// 写锁竞争：另一个连接持有 BEGIN IMMEDIATE 写锁时，本库的 insert 不能卡死协调器。
    #[cfg(windows)]
    #[test]
    fn sqlite_write_lock_contention_is_reported_not_hung() {
        let dir = temp_dir("sqlite-lock");
        let path = dir.join("history.db");
        let db = winsqlite::HistoryDb::open(&path).unwrap();
        let client = winsqlite::HistoryDb::open(&path).unwrap();
        // 用独立连接占住写锁（BEGIN IMMEDIATE 不释放）。
        let _ = client.count().unwrap();
        // 通过另一个线程对同一文件执行 BEGIN IMMEDIATE … 持有 500ms 写锁。
        let lock_path = path.clone();
        let locker = std::thread::spawn(move || {
            let held = winsqlite::HistoryDb::open(&lock_path).unwrap();
            let _ = held.exec("BEGIN IMMEDIATE; INSERT INTO entries(ts,text,mode,ms,chars) VALUES('t','x','offline',1,1);");
            std::thread::sleep(std::time::Duration::from_millis(600));
            let _ = held.exec("ROLLBACK;");
        });
        std::thread::sleep(std::time::Duration::from_millis(80));
        let started = std::time::Instant::now();
        let res = db.insert(&HistoryEntry::new_now("写锁竞争", "offline", 10));
        let elapsed = started.elapsed();
        locker.join().unwrap();
        // 能等待后成功，或在 busy timeout 后报错，但都必须返回且耗时受控。
        match res {
            Ok(id) => assert!(id > 0),
            Err(e) => assert!(format!("{e}").to_ascii_lowercase().contains("busy") || format!("{e}").contains("locked"), "err={e}"),
        }
        assert!(elapsed < std::time::Duration::from_secs(10), "elapsed={elapsed:?}");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn override_dir_accepts_msys_path() {
        #[cfg(windows)]
        {
            let got = normalize_override_dir(std::ffi::OsStr::new("/c/Users/test/data"));
            assert_eq!(got, std::path::PathBuf::from(r"C:\Users\test\data"));
            let plain = normalize_override_dir(std::ffi::OsStr::new(r"C:\data"));
            assert_eq!(plain, std::path::PathBuf::from(r"C:\data"));
        }
    }
}
