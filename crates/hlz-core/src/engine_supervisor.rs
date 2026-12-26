//! 引擎子进程守护：只管理自己拉起的 `audiocpp_server.exe`。
//!
//! 原则（方案 B）：
//! - 只连回环地址；不信任“端口上有 /health”就算自己的引擎，外部服务必须显式选择复用。
//! - 启动前验证引擎文件（绝对路径 + 清单体积与 sha256）、模型文件体积、线程数 > 0。
//! - 子进程用独立 TEMP/TMP、隐藏窗口、cwd=引擎根，持有 Child 句柄；停止只杀自己拉起的进程。
//! - 启动超时、退避重试、次数上限、手动恢复四件事分开；异常不自动重放录音。

use crate::resources::{embedded_manifest, file_sha256, Manifest};
use hlz_engine::EngineClient;
use hlz_storage::DataPaths;
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// 启动等待上限（单次尝试）。
pub const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
/// 自动重试的总次数上限（含首次）。
pub const MAX_START_ATTEMPTS: u32 = 3;
/// 两次尝试之间的退避间隔。
pub const BACKOFF_MS: [u64; 3] = [500, 1_500, 4_000];
const POLL_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupervisorError {
    /// 端口已被其他进程占用（不是本守护拉起的子进程）。
    PortInUse(u16),
    /// 显式要求复用外部引擎，但探测失败或没有可用模型。
    UnknownService(u16),
    MissingEngine,
    InvalidEngine(String),
    MissingModel(String),
    Io(String),
    /// 本轮启动超时且已用完自动重试，需要手动恢复。
    ManualRecovery(String),
}

impl std::fmt::Display for SupervisorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PortInUse(p) => write!(
                f,
                "端口 {p} 已被其他服务占用；已停止自动启动，也不会向该服务发送录音。确认是可信的已有引擎后，用 `listen --reuse-external` 显式复用"
            ),
            Self::UnknownService(p) => write!(f, "端口 {p} 上的服务未通过健康检查或没有可用模型，不能复用"),
            Self::MissingEngine => write!(f, "找不到通过校验的语音识别引擎（audiocpp_server.exe）"),
            Self::InvalidEngine(e) => write!(f, "引擎文件校验失败: {e}"),
            Self::MissingModel(e) => write!(f, "模型不可用: {e}"),
            Self::Io(e) => write!(f, "引擎守护 I/O 错误: {e}"),
            Self::ManualRecovery(e) => {
                write!(f, "引擎启动已失败 {MAX_START_ATTEMPTS} 次，进入手动恢复状态（不再自动重试）: {e}")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineState {
    Stopped,
    RunningManaged,
    ReusedExternal,
    Failed,
    ManualRecovery,
}

/// 已校验的引擎选择结果。
#[derive(Debug, Clone)]
struct EngineChoice {
    exe: PathBuf,
    dir: PathBuf,
    backend: String,
}

pub struct EngineSupervisor {
    paths: DataPaths,
    port: u16,
    reuse_external: bool,
    explicit_engine: Option<PathBuf>,
    child: Option<Child>,
    state: EngineState,
    attempts: u32,
    last_error: Option<String>,
    /// 用户选定的模型 id；`None` 时按清单顺序挑第一个体积匹配的模型。
    selected_model: Option<String>,
}

impl EngineSupervisor {
    /// 构造守护对象；不在构造时触碰磁盘或网络。
    pub fn new(paths: &DataPaths, port: u16, reuse_external: bool, explicit_engine: Option<PathBuf>) -> Result<Self, SupervisorError> {
        if port == 0 {
            return Err(SupervisorError::Io("引擎端口必须是非零的回环端口".to_string()));
        }
        if let Some(p) = &explicit_engine {
            if !p.is_absolute() {
                return Err(SupervisorError::InvalidEngine(format!("显式引擎路径必须是绝对路径: {}", p.display())));
            }
        }
        Ok(Self {
            paths: paths.clone(),
            port,
            reuse_external,
            explicit_engine,
            child: None,
            state: EngineState::Stopped,
            attempts: 0,
            last_error: None,
            selected_model: None,
        })
    }

    /// 记住用户点选的识别模型；下一次 `ensure_ready` 会只用它，找不到就直接报错。
    pub fn set_selected_model(&mut self, id: Option<String>) {
        self.selected_model = id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    }

    #[must_use]
    pub fn state(&self) -> EngineState {
        self.state
    }

    #[must_use]
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    #[must_use]
    pub fn is_managed_running(&self) -> bool {
        self.state == EngineState::RunningManaged
    }

    /// 手动恢复：仅在运维者明确处理后调用，重置尝试次数并停掉自己拉起的残留子进程。
    pub fn reset_manual(&mut self) {
        self.stop();
        self.attempts = 0;
        self.last_error = None;
        self.state = EngineState::Stopped;
    }

    /// 确保引擎可用：外部复用需显式开关；否则只拉起并验证自己的子进程。
    pub fn ensure_ready(&mut self) -> Result<(), SupervisorError> {
        match self.state {
            EngineState::RunningManaged => {
                if self.health_ok() {
                    return Ok(());
                }
                self.stop_owned_child();
                self.last_error = Some("自建引擎失去响应".to_string());
            }
            EngineState::ReusedExternal => {
                if self.health_ok() {
                    return Ok(());
                }
                self.state = EngineState::Failed;
                self.last_error = Some("外部引擎失去响应（不会自动重放录音）".to_string());
                return Err(SupervisorError::UnknownService(self.port));
            }
            EngineState::ManualRecovery => {
                return Err(SupervisorError::ManualRecovery(self.last_error.clone().unwrap_or_default()));
            }
            _ => {}
        }
        if self.reuse_external {
            if self.health_ok() {
                self.state = EngineState::ReusedExternal;
                return Ok(());
            }
            self.state = EngineState::Failed;
            let e = SupervisorError::UnknownService(self.port);
            self.last_error = Some(e.to_string());
            return Err(e);
        }
        if port_in_use(self.port) {
            self.state = EngineState::Failed;
            let e = SupervisorError::PortInUse(self.port);
            self.last_error = Some(e.to_string());
            return Err(e);
        }
        let choice = match self.locate_engine() {
            Ok(c) => c,
            Err(e) => {
                self.state = EngineState::Failed;
                self.last_error = Some(e.to_string());
                return Err(e);
            }
        };
        let config = match self.prepare_config(&choice.backend) {
            Ok(c) => c,
            Err(e) => {
                self.state = EngineState::Failed;
                self.last_error = Some(e.to_string());
                return Err(e);
            }
        };
        let mut last = String::new();
        while self.attempts < MAX_START_ATTEMPTS {
            self.attempts += 1;
            match self.spawn_once(&choice, &config) {
                Ok(mut child) => {
                    let client = EngineClient::from_port(self.port).map_err(|e| SupervisorError::Io(e.to_string()))?;
                    let deadline = Instant::now() + STARTUP_TIMEOUT;
                    loop {
                        if let Ok(Some(status)) = child.try_wait() {
                            last = format!("引擎进程提前退出（{status}）");
                            break;
                        }
                        if let Ok(h) = client.health() {
                            if h.is_ok() && h.models >= 1 {
                                self.child = Some(child);
                                self.state = EngineState::RunningManaged;
                                return Ok(());
                            }
                        }
                        if Instant::now() >= deadline {
                            last = "引擎在启动等待上限内未就绪".to_string();
                            let _ = child.kill();
                            let _ = child.wait();
                            break;
                        }
                        std::thread::sleep(POLL_INTERVAL);
                    }
                }
                Err(e) => last = e.to_string(),
            }
            if self.attempts < MAX_START_ATTEMPTS {
                std::thread::sleep(Duration::from_millis(BACKOFF_MS[(self.attempts - 1) as usize % BACKOFF_MS.len()]));
                if port_in_use(self.port) {
                    last = format!("端口 {} 被其他服务占用", self.port);
                    break;
                }
            }
        }
        self.state = EngineState::ManualRecovery;
        self.last_error = Some(last.clone());
        Err(SupervisorError::ManualRecovery(last))
    }

    /// 停止自己拉起的子进程；对外部复用的服务不做任何操作。
    pub fn stop(&mut self) {
        self.stop_owned_child();
        if self.state == EngineState::RunningManaged || self.state == EngineState::ReusedExternal {
            self.state = EngineState::Stopped;
        }
    }

    fn stop_owned_child(&mut self) {
        if let Some(mut child) = self.child.take() {
            if let Ok(None) = child.try_wait() {
                let _ = child.kill();
            }
            let _ = child.wait();
        }
    }

    fn health_ok(&self) -> bool {
        EngineClient::from_port(self.port)
            .ok()
            .and_then(|c| c.health().ok())
            .map(|h| h.is_ok() && h.models >= 1)
            .unwrap_or(false)
    }

    /// 只选中**本机显卡推荐的那一种**引擎（NVIDIA → CUDA、Intel/AMD → Vulkan、无卡 → CPU）。
    /// 推荐目录顺序：数据目录/backends（本程序下载安装）> exe 旁 resources/backends > exe 旁 backends > 旧便携版。
    /// 其它构建即使躺在旧目录里也不会被拿来启动，也不做“推荐引擎坏了就换一个”的静默降级。
    fn locate_engine(&self) -> Result<EngineChoice, SupervisorError> {
        let manifest = embedded_manifest().map_err(SupervisorError::InvalidEngine)?;
        let plan = hlz_platform::gpu::cached_plan();
        if let Some(exe) = &self.explicit_engine {
            let choice = verify_engine_choice(&manifest, exe).ok_or_else(|| {
                SupervisorError::InvalidEngine(format!("{} 与资源清单中的任何引擎都不匹配", exe.display()))
            })?;
            let wanted = engine_backend_from_id(&plan.engine_id);
            if Some(choice.backend.as_str()) != wanted {
                return Err(SupervisorError::InvalidEngine(format!(
                    "显式引擎是 {}，而本机显卡推荐的是 {}（{}）；只运行推荐的引擎",
                    choice.backend, plan.label, plan.engine_id
                )));
            }
            return Ok(choice);
        }
        let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
        let roots = crate::resources::engine_root_candidates(&self.paths, None, exe_dir.as_deref());
        locate_recommended(&manifest, &roots, &plan.engine_id)
    }

    /// 生成并原子写入本数据目录的 `server.json`；返回配置路径。
    fn prepare_config(&self, backend: &str) -> Result<PathBuf, SupervisorError> {
        let manifest = embedded_manifest().map_err(SupervisorError::InvalidEngine)?;
        let model = find_model(&manifest, &self.paths.models, self.selected_model.as_deref()).map_err(SupervisorError::MissingModel)?;
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).max(2) / 2;
        let value = build_server_config(&ModelPaths { offline: model.clone() }, self.port, backend, 0, threads.max(1));
        let dir = self.paths.root.clone();
        fs::create_dir_all(&dir).map_err(|e| SupervisorError::Io(e.to_string()))?;
        fs::create_dir_all(self.paths.logs_dir()).map_err(|e| SupervisorError::Io(e.to_string()))?;
        fs::create_dir_all(self.paths.tmp_dir()).map_err(|e| SupervisorError::Io(e.to_string()))?;
        let path = self.paths.server_json();
        let tmp = dir.join(format!(".server.json.tmp-{}-{}", std::process::id(), nanos()));
        {
            let mut f = fs::File::create(&tmp).map_err(|e| SupervisorError::Io(e.to_string()))?;
            let body = serde_json::to_vec_pretty(&value).map_err(|e| SupervisorError::Io(e.to_string()))?;
            f.write_all(&body).map_err(|e| SupervisorError::Io(e.to_string()))?;
            f.sync_all().map_err(|e| SupervisorError::Io(e.to_string()))?;
        }
        fs::rename(&tmp, &path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            SupervisorError::Io(e.to_string())
        })?;
        Ok(path)
    }

    fn spawn_once(&self, choice: &EngineChoice, config: &Path) -> Result<Child, SupervisorError> {
        let logs = self.paths.logs_dir();
        let make_log = |name: &str| -> Result<fs::File, SupervisorError> {
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(logs.join(name))
                .map_err(|e| SupervisorError::Io(e.to_string()))
        };
        let stdout = make_log("server.out.txt")?;
        let stderr = make_log("server.err.txt")?;
        let log_file = logs.join("server.log");
        let mut cmd = Command::new(&choice.exe);
        cmd.arg("--config").arg(config).arg("--log").arg("--log-file").arg(&log_file);
        if choice.exe.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("audiocpp_server.exe")) {
            if let Some(arg) = backend_arg(&choice.backend) {
                cmd.arg("--backend").arg(arg).arg("--device").arg("0");
            }
        }
        cmd.current_dir(&choice.dir)
            .env("TEMP", self.paths.tmp_dir())
            .env("TMP", self.paths.tmp_dir())
            .stdin(Stdio::null())
            .stdout(Stdio::from(stdout))
            .stderr(Stdio::from(stderr));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.spawn().map_err(|e| SupervisorError::Io(format!("启动引擎失败: {e}")))
    }

    /// 探测端口上是否已有服务在监听（不代表身份）。
    #[must_use]
    pub fn port_has_listener(&self) -> bool {
        port_in_use(self.port)
    }
}

impl Drop for EngineSupervisor {
    fn drop(&mut self) {
        self.stop_owned_child();
    }
}

/// 与旧版 engine.py 对齐的 `--backend` 参数；CPU 版不加参数。
fn backend_arg(backend: &str) -> Option<&'static str> {
    match backend {
        "vulkan" => Some("vulkan"),
        "cuda" | "cuda12.4" | "cuda13.3" => Some("cuda"),
        _ => None,
    }
}

fn nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

fn port_in_use(port: u16) -> bool {
    if port == 0 {
        return false;
    }
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    if TcpStream::connect_timeout(&addr, Duration::from_millis(250)).is_ok() {
        return true;
    }
    // 监听但拒绝连接的端口同样算被占用（绑定探测仅用于判定，不保留监听）。
    match TcpListener::bind(addr) {
        Ok(l) => {
            drop(l);
            false
        }
        Err(_) => true,
    }
}

fn verify_engine_choice(manifest: &Manifest, exe: &Path) -> Option<EngineChoice> {
    let file_name = exe.file_name()?.to_str()?;
    if !file_name.eq_ignore_ascii_case("audiocpp_server.exe") {
        return None;
    }
    let meta = fs::metadata(exe).ok()?;
    if !meta.is_file() {
        return None;
    }
    let actual = file_sha256(exe).ok()?;
    let normalized = exe.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
    let mut backend = None;
    for e in &manifest.engines {
        let rel = e.file.replace('/', "\\").to_ascii_lowercase();
        if meta.len() == e.bytes && actual.eq_ignore_ascii_case(&e.sha256) && normalized.ends_with(&rel) {
            backend = engine_backend_from_id(&e.id).map(str::to_string);
            break;
        }
    }
    let backend = backend?;
    let dir = exe.parent()?;
    // 引擎根：bin-vulkan/ 或 bin/ 的上一级。
    let root = if dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("bin")) {
        dir.parent().unwrap_or(dir)
    } else {
        dir
    };
    Some(EngineChoice { exe: exe.to_path_buf(), dir: root.to_path_buf(), backend })
}

/// 资源清单里的引擎 id → backend 名（既写入 server.json 的 `backend`，也决定 `--backend` 参数）。
fn engine_backend_from_id(id: &str) -> Option<&'static str> {
    match id {
        "vulkan-server" => Some("vulkan"),
        "cpu-server" => Some("cpu"),
        "cuda12.4-server" => Some("cuda12.4"),
        "cuda13.3-server" => Some("cuda13.3"),
        _ => None,
    }
}

/// 在候选根里只找推荐的那一种引擎，并做体积 + sha256 校验；不降级到其它构建。
fn locate_recommended(manifest: &Manifest, roots: &[PathBuf], recommended_id: &str) -> Result<EngineChoice, SupervisorError> {
    let Some(wanted_backend) = engine_backend_from_id(recommended_id) else {
        return Err(SupervisorError::InvalidEngine(format!("资源清单里的引擎 id 无法识别: {recommended_id}")));
    };
    let Some(asset) = manifest.engines.iter().find(|e| e.id == recommended_id) else {
        return Err(SupervisorError::InvalidEngine(format!("资源清单缺少本机推荐的引擎条目: {recommended_id}")));
    };
    let mut mismatched: Option<String> = None;
    for root in roots {
        let exe = root.join(&asset.file);
        if !exe.is_file() {
            continue;
        }
        if let Some(choice) = verify_engine_choice(manifest, &exe) {
            if choice.backend == wanted_backend {
                return Ok(choice);
            }
        }
        mismatched = Some(format!("{} 体积或 sha256 与清单不符", exe.display()));
    }
    Err(match mismatched {
        Some(e) => SupervisorError::InvalidEngine(e),
        None => SupervisorError::MissingEngine,
    })
}

/// 解析模型文件：按清单里的相对路径在本机模型目录中找，存在且体积一致才算可用。
fn find_model(manifest: &Manifest, models_dir: &Path, preferred: Option<&str>) -> Result<PathBuf, String> {
    if let Some(id) = preferred.map(str::trim).filter(|s| !s.is_empty()) {
        let Some(m) = manifest.models.iter().find(|m| m.id == id) else {
            return Err(format!("选中的模型 `{id}` 不在资源清单里"));
        };
        let path = models_dir.join(&m.file);
        return match fs::metadata(&path) {
            Ok(meta) if meta.is_file() && meta.len() == m.bytes => Ok(path),
            Ok(meta) if meta.is_file() => Err(format!(
                "选中的模型「{}」体积不符（期望 {}，实际 {}）；请重新校验或下载",
                m.label, m.bytes, meta.len()
            )),
            _ => Err(format!("选中的模型「{}」尚未下载到 {}", m.label, path.display())),
        };
    }
    let mut reasons = Vec::new();
    for m in &manifest.models {
        let path = models_dir.join(&m.file);
        match fs::metadata(&path) {
            Ok(meta) if meta.is_file() && meta.len() == m.bytes => return Ok(path),
            Ok(meta) if meta.is_file() => reasons.push(format!("{} 体积不符（期望 {} 实际 {}）", path.display(), m.bytes, meta.len())),
            _ => {}
        }
    }
    if reasons.is_empty() {
        Err(format!("模型目录 {} 中未找到清单里的 GGUF 模型", models_dir.display()))
    } else {
        Err(reasons.join("；"))
    }
}

struct ModelPaths {
    offline: PathBuf,
}

/// 构建 server.json（与旧版字段一致），显式保证 host 为回环、threads >= 1。
fn build_server_config(model: &ModelPaths, port: u16, backend: &str, device: i32, threads: usize) -> Value {
    let offline = model.offline.to_string_lossy().into_owned();
    json!({
        "_comment": "由 hlz-core 自动生成，每次启动前重写。",
        "host": "127.0.0.1",
        "port": port,
        "backend": backend,
        "device": device,
        "threads": threads.max(1),
        "lazy_load": true,
        "max_loaded_models": 1,
        "ui": false,
        "ui_management": false,
        "models": [
            {"id": "r2t2-asr", "family": "confucius4_r2t2", "path": offline, "task": "asr", "mode": "offline"},
            {
                "id": "r2t2-asr-stream", "family": "confucius4_r2t2", "path": offline, "task": "asr", "mode": "streaming",
                "session_options": {"confucius4_r2t2.chunk_size_ms": 800}
            }
        ]
    })
}

#[cfg(test)]
mod tests {
    // legacy layout: <task>/src/crates/hlz-core -> <task>/tmp ; fresh checkout: <repo>/crates/hlz-core -> <repo>/tmp
    fn test_tmp() -> std::path::PathBuf {
        let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let is_legacy = crate_dir
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.file_name())
            .map(|n| n == "src")
            .unwrap_or(false);
        let task_root = if is_legacy { crate_dir.join("../../..") } else { crate_dir.join("../..") };
        task_root.join("tmp").join("cargo-test")
    }

    use super::*;

    #[test]
    fn server_config_is_loopback_and_well_formed() {
        let m = ModelPaths { offline: PathBuf::from(r"D:\models\r2t2-q4_k_m\r2t2-q4_k_m.gguf") };
        let v = build_server_config(&m, 8477, "vulkan", 0, 0);
        assert_eq!(v["host"], "127.0.0.1");
        assert_eq!(v["port"], 8477);
        assert_eq!(v["backend"], "vulkan");
        assert_eq!(v["threads"], 1, "threads 必须 >= 1");
        assert_eq!(v["models"].as_array().unwrap().len(), 2);
        assert_eq!(v["models"][0]["mode"], "offline");
        assert_eq!(v["models"][1]["mode"], "streaming");
        assert_eq!(v["models"][0]["path"], m.offline.to_string_lossy().as_ref());
    }

    #[test]
    fn occupied_port_is_refused_without_spawning() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let dir = test_tmp().join("supervisor-port");
        let paths = DataPaths::from_root(dir, hlz_storage::DataMode::Override);
        let mut sup = EngineSupervisor::new(&paths, port, false, None).unwrap();
        let err = sup.ensure_ready().unwrap_err();
        assert!(matches!(err, SupervisorError::PortInUse(p) if p == port), "err={err}");
        assert_eq!(sup.state(), EngineState::Failed);
        assert!(sup.child.is_none());
        assert!(!paths.root.exists(), "端口被占用时不应写 server.json 或任何数据");
        // 显式复用但端口上不是可信引擎：同样拒绝
        let mut reuse = EngineSupervisor::new(&paths, port, true, None).unwrap();
        assert!(matches!(reuse.ensure_ready(), Err(SupervisorError::UnknownService(_))));
        drop(listener);
    }

    #[test]
    fn relative_or_non_engine_path_rejected() {
        let dir = test_tmp();
        let paths = DataPaths::from_root(dir.join("hlz-sup-test"), hlz_storage::DataMode::Override);
        assert!(matches!(
            EngineSupervisor::new(&paths, 8477, false, Some(PathBuf::from("audiocpp_server.exe"))),
            Err(SupervisorError::InvalidEngine(_))
        ));
        assert!(matches!(EngineSupervisor::new(&paths, 0, false, None), Err(SupervisorError::Io(_))));
        let manifest = embedded_manifest().unwrap();
        assert!(verify_engine_choice(&manifest, &dir.join("audiocpp_server.exe")).is_none());
        assert!(verify_engine_choice(&manifest, Path::new("C:/Windows/System32/notepad.exe")).is_none());
    }

    #[test]
    fn manual_recovery_does_not_retry_until_reset() {
        let dir = test_tmp().join(format!("hlz-sup-manual-{}", std::process::id()));
        let paths = DataPaths::from_root(dir, hlz_storage::DataMode::Override);
        let mut sup = EngineSupervisor::new(&paths, 6553, false, None).unwrap();
        sup.state = EngineState::ManualRecovery;
        sup.last_error = Some("startup failed".into());
        sup.attempts = MAX_START_ATTEMPTS;
        assert!(matches!(sup.ensure_ready(), Err(SupervisorError::ManualRecovery(_))));
        assert_eq!(sup.attempts, MAX_START_ATTEMPTS, "手动恢复前不再自动尝试");
        sup.reset_manual();
        assert_eq!(sup.state(), EngineState::Stopped);
        assert_eq!(sup.attempts, 0);
    }

    #[test]
    fn backend_mapping_and_args() {
        assert_eq!(engine_backend_from_id("vulkan-server"), Some("vulkan"));
        assert_eq!(engine_backend_from_id("cpu-server"), Some("cpu"));
        assert_eq!(engine_backend_from_id("cuda12.4-server"), Some("cuda12.4"));
        assert_eq!(engine_backend_from_id("cuda13.3-server"), Some("cuda13.3"));
        assert_eq!(engine_backend_from_id("rocm-server"), None);
        assert_eq!(backend_arg("vulkan"), Some("vulkan"));
        assert_eq!(backend_arg("cuda12.4"), Some("cuda"));
        assert_eq!(backend_arg("cuda13.3"), Some("cuda"));
        assert_eq!(backend_arg("cpu"), None);
    }

    #[test]
    fn locate_only_the_recommended_engine_build() {
        let dir = test_tmp().join(format!("hlz-sup-recommend-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let assets = [
            ("vulkan-server", "bin-vulkan/audiocpp_server.exe", b"vulkan-engine-bytes".as_slice()),
            ("cpu-server", "bin/audiocpp_server.exe", b"cpu-engine-bytes".as_slice()),
            ("cuda12.4-server", "bin-cuda12.4/audiocpp_server.exe", b"cuda-engine-bytes".as_slice()),
            ("cuda13.3-server", "bin-cuda13.3/audiocpp_server.exe", b"cuda13-engine-bytes".as_slice()),
        ];
        let mut engines = Vec::new();
        for (id, file, payload) in assets {
            let exe = dir.join(file);
            // cuda13.3 条目留在清单里但不落盘：模拟「推荐了但还没下载」。
            if id != "cuda13.3-server" {
                fs::create_dir_all(exe.parent().unwrap()).unwrap();
                fs::write(&exe, payload).unwrap();
            }
            engines.push(crate::resources::EngineAsset {
                id: id.into(),
                label: id.into(),
                file: file.into(),
                bytes: payload.len() as u64,
                sha256: if exe.is_file() { file_sha256(&exe).unwrap() } else { "0".repeat(64) },
                url: String::new(),
                archive_bytes: 0,
                archive_sha256: String::new(),
                cudart_url: String::new(),
                cudart_bytes: 0,
                cudart_sha256: String::new(),
            });
        }
        let manifest = crate::resources::Manifest { version: 2, generated: String::new(), engines, models: Vec::new() };
        let roots = vec![dir.clone()];
        // 三种构建的文件都躺在同一目录里，也只返回推荐的那一种。
        let v = locate_recommended(&manifest, &roots, "vulkan-server").unwrap();
        assert_eq!((v.backend.as_str(), v.dir.as_path()), ("vulkan", dir.as_path()));
        assert_eq!(v.exe.file_name().and_then(|n| n.to_str()), Some("audiocpp_server.exe"));
        let c = locate_recommended(&manifest, &roots, "cpu-server").unwrap();
        assert_eq!(c.backend, "cpu");
        assert_eq!(c.dir, dir, "cpu 的 bin/ 上一级同样是 backends 根");
        let u = locate_recommended(&manifest, &roots, "cuda12.4-server").unwrap();
        assert_eq!(u.backend, "cuda12.4");
        // 推荐 CUDA 13.3 但本机还没有这个文件：报缺，不拿旁边的 Vulkan/CPU 顶上。
        assert!(matches!(locate_recommended(&manifest, &roots, "cuda13.3-server"), Err(SupervisorError::MissingEngine)));
        // 推荐引擎文件被改坏：报校验失败，同样不降级。
        fs::write(dir.join("bin-cuda12.4/audiocpp_server.exe"), b"tampered").unwrap();
        let err = locate_recommended(&manifest, &roots, "cuda12.4-server").unwrap_err();
        assert!(matches!(err, SupervisorError::InvalidEngine(ref e) if e.contains("不符") || e.contains("校验")), "err={err}");
        // 未知推荐 id、或清单里根本没有该条目：直接报错。
        assert!(matches!(locate_recommended(&manifest, &roots, "rocm-server"), Err(SupervisorError::InvalidEngine(_))));
        let mut without13 = manifest.clone();
        without13.engines.retain(|e| e.id != "cuda13.3-server");
        assert!(matches!(locate_recommended(&without13, &roots, "cuda13.3-server"), Err(SupervisorError::InvalidEngine(_))));
        let _ = fs::remove_dir_all(&dir);
    }
}
