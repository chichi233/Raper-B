use hlz_core::{default_engine_port, doctor, read_basic_settings, summarize_paths, transcribe_wav};
use hlz_pill::{Pill, PillState};
use hlz_storage::DataPaths;
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

fn usage() -> &'static str {
    "hlz-core — 话痨熊 Rust 核心 CLI
用法:
  hlz-core doctor [--port N]          只读检查数据目录、热词与引擎健康
  hlz-core paths                      打印当前数据根与文件位置
  hlz-core config                     读取设置摘要（不写任何文件）
  hlz-core resources [check] [--no-hash] [--json]
                                      校验引擎与模型资源（默认算 sha256；全部通过返回 0）
  hlz-core transcribe --wav FILE [--model r2t2-asr] [--language Chinese] [--prompt TEXT] [--port N]
  hlz-core listen [--port N] [--reuse-external] [--engine PATH]
                                      常驻听写守护（热键 → 录音 → 转写 → 注入）
  hlz-core listen --check-hotkey      只注册热键并立即退出，验证热键是否被占用
  hlz-core listen --no-overlay        不显示录音胶囊（覆盖设置里的 overlay=true）
  hlz-core preview-overlay            依次演示胶囊各状态并退出（验收外观用）
  hlz-core version

listen 的引擎策略：默认只使用并拉起经过校验的自建引擎；端口被未知服务占用时拒绝启动，
不会把录音发给它。只有显式 --reuse-external 才复用端口上已有的引擎。
"
}

#[derive(Debug)]
struct Args {
    port: u16,
    wav: Option<PathBuf>,
    model: Option<String>,
    language: Option<String>,
    prompt: Option<String>,
    check_hotkey: bool,
    no_overlay: bool,
    reuse_external: bool,
    engine: Option<PathBuf>,
    no_hash: bool,
    json: bool,
    help: bool,
}

fn parse_args(cmd: &str, rest: &[String]) -> Result<Args, String> {
    let mut a = Args {
        port: default_engine_port(),
        wav: None,
        model: None,
        language: None,
        prompt: None,
        check_hotkey: false,
        no_overlay: false,
        reuse_external: false,
        engine: None,
        no_hash: false,
        json: false,
        help: false,
    };
    let known = |flag: &str| matches!(
        flag,
        "--port" | "--wav" | "--model" | "--language" | "--prompt" | "--check-hotkey" | "--no-overlay"
            | "--reuse-external" | "--engine" | "--no-hash" | "--json" | "--help" | "-h"
    );
    let mut i = 0;
    while i < rest.len() {
        let key = rest[i].as_str();
        // 兼容 `resources check` 写法：check 是默认动作，可省略。
        if cmd == "resources" && i == 0 && key == "check" {
            i += 1;
            continue;
        }
        if !known(key) {
            return Err(format!("未知参数: {key}（hlz-core {cmd} --help 查看用法）"));
        }
        let take_value = |i: &mut usize| -> Result<String, String> {
            let v = rest.get(*i + 1).cloned().ok_or_else(|| format!("参数 {key} 缺少取值"))?;
            *i += 2;
            Ok(v)
        };
        match key {
            "--port" => {
                let v = take_value(&mut i)?;
                a.port = v.parse::<u16>().map_err(|_| format!("--port 取值无效: {v}（应为 1..65535 的整数）"))?;
                if a.port == 0 {
                    return Err("--port 取值无效: 0（应为 1..65535 的整数）".to_string());
                }
            }
            "--wav" => { a.wav = Some(PathBuf::from(take_value(&mut i)?)); }
            "--model" => { a.model = Some(take_value(&mut i)?); }
            "--language" => { a.language = Some(take_value(&mut i)?); }
            "--prompt" => { a.prompt = Some(take_value(&mut i)?); }
            "--engine" => { a.engine = Some(PathBuf::from(take_value(&mut i)?)); }
            "--check-hotkey" => { a.check_hotkey = true; i += 1; }
            "--no-overlay" => { a.no_overlay = true; i += 1; }
            "--reuse-external" => { a.reuse_external = true; i += 1; }
            "--no-hash" => { a.no_hash = true; i += 1; }
            "--json" => { a.json = true; i += 1; }
            "--help" | "-h" => { a.help = true; i += 1; }
            _ => unreachable!(),
        }
    }
    Ok(a)
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        print!("{}", usage());
        return ExitCode::SUCCESS;
    };
    if cmd == "--help" || cmd == "-h" {
        print!("{}", usage());
        return ExitCode::SUCCESS;
    }
    let parsed = match parse_args(cmd, &args[1..]) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("参数错误: {e}");
            return ExitCode::FAILURE;
        }
    };
    if parsed.help {
        print!("{}", usage());
        return ExitCode::SUCCESS;
    }
    let exe_dir = env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from));
    let paths = DataPaths::discover(None, exe_dir.as_deref());
    let port = parsed.port;

    match cmd {
        "version" => {
            println!("hlz-core {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "paths" => {
            let s = summarize_paths(&paths);
            println!("data_root={}", paths.root.display());
            println!("settings_path={}", s.settings_path);
            println!("history_path={}", s.history_path);
            println!("models_dir={}", paths.models.display());
            println!("hotwords={}", s.hotwords);
            ExitCode::SUCCESS
        }
        "config" => match read_basic_settings(&paths) {
            Ok((hotkey, autostart)) => {
                println!("hotkey={hotkey}");
                println!("autostart={autostart}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("读取配置失败: {e}");
                ExitCode::FAILURE
            }
        },
        "resources" => run_resources(&paths, exe_dir.as_deref(), !parsed.no_hash, parsed.json),
        "doctor" => {
            let report = doctor(&paths, port);
            println!("data_root={}", report.data_root);
            println!("config_exists={}", report.config_exists);
            println!("hotword_count={}", report.hotword_count);
            println!("engine_url={}", report.engine_url);
            match &report.engine_health {
                Ok(h) => {
                    println!("engine_health={h}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    println!("engine_health=unreachable ({e})");
                    ExitCode::FAILURE
                }
            }
        }
        "transcribe" => {
            let Some(path) = parsed.wav else {
                eprintln!("缺少 --wav FILE");
                return ExitCode::FAILURE;
            };
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("读取 WAV 失败: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let model = parsed.model.unwrap_or_else(|| "r2t2-asr".to_string());
            let language = parsed.language.unwrap_or_else(|| "Chinese".to_string());
            let prompt = parsed.prompt.unwrap_or_else(|| "语音输入法，Confucius4-R2T2，audio.cpp".to_string());
            match transcribe_wav(bytes, &model, &language, &prompt, port) {
                Ok(r) => {
                    println!("{}", r.text);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("转写失败: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "listen" => run_listen(&paths, &parsed),
        "preview-overlay" => preview_overlay(),
        _ => {
            eprintln!("未知命令: {cmd}\n{}", usage());
            ExitCode::FAILURE
        }
    }
}

fn run_resources(paths: &DataPaths, exe_dir: Option<&std::path::Path>, hash: bool, json: bool) -> ExitCode {
    let manifest = match hlz_core::resources::embedded_manifest() {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let statuses = hlz_core::resources::check_resources(&manifest, paths, exe_dir, None, None, hash);
    if json {
        match serde_json::to_string_pretty(&statuses) {
            Ok(s) => println!("{s}"),
            Err(e) => {
                eprintln!("序列化失败: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        for s in &statuses {
            println!("{}", s.summary());
        }
    }
    if statuses.iter().all(|s| s.ok) { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// 录音胶囊外观验收：依次走 录音（合成响度/频段）→ 转写扫光 → 警告 → 错误 → 完成，
/// 每段之间留出间隔，便于截图核对；不触碰真实麦克风与转写引擎。
fn preview_overlay() -> ExitCode {
    #[cfg(not(windows))]
    {
        eprintln!("preview-overlay 仅支持 Windows");
        ExitCode::FAILURE
    }
    #[cfg(windows)]
    {
        use std::time::Instant;

        let pill = match Pill::start(96) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("胶囊窗口不可用: {e}");
                return ExitCode::FAILURE;
            }
        };
        println!("preview: recording");
        pill.show(PillState::Recording, 0);
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_millis(1600) {
            let t = t0.elapsed().as_secs_f32();
            let loud = 0.35 + 0.35 * (t * 4.0).sin().abs();
            pill.set_level(loud);
            let bands: [f32; 5] = std::array::from_fn(|i| {
                0.45 + 0.45 * (t * (2.2 + i as f32 * 0.8) + i as f32 * 0.6).sin().abs()
            });
            pill.set_bands(&bands);
            std::thread::sleep(Duration::from_millis(25));
        }
        println!("preview: transcribing");
        pill.show(PillState::Transcribing, 0);
        std::thread::sleep(Duration::from_millis(1200));
        println!("preview: warn(empty)");
        pill.show(PillState::Warn, 900);
        std::thread::sleep(Duration::from_millis(1300));
        println!("preview: error");
        pill.show(PillState::Error, 900);
        std::thread::sleep(Duration::from_millis(1300));
        println!("preview: ok");
        pill.show(PillState::Ok, 600);
        std::thread::sleep(Duration::from_millis(1000));
        println!("preview: done");
        ExitCode::SUCCESS
    }
}

fn run_listen(paths: &DataPaths, a: &Args) -> ExitCode {
    #[cfg(not(windows))]
    {
        let _ = (paths, a);
        eprintln!("listen 仅支持 Windows");
        ExitCode::FAILURE
    }
    #[cfg(windows)]
    {
        windows_listen::run(paths, a.port, a.check_hotkey, a.no_overlay, a.reuse_external, a.engine.clone())
    }
}

#[cfg(windows)]
mod windows_listen {
    use super::*;
    use hlz_core::runtime::{run_service, ServiceOptions};

    pub fn run(
        paths: &DataPaths,
        port: u16,
        check_hotkey: bool,
        no_overlay: bool,
        reuse_external: bool,
        engine: Option<PathBuf>,
    ) -> ExitCode {
        let opts = ServiceOptions { port, check_hotkey, no_overlay, reuse_external, engine };
        if run_service(paths, &opts, None) == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}
