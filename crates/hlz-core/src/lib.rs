//! 话痨熊 Rust 核心：CLI 与可复用的命令实现。
pub mod coordinator;
pub mod dictation;
pub mod engine_supervisor;
pub mod resources;
pub mod runtime;
pub mod translate;

use hlz_engine::{EngineClient, TranscribeRequest, DEFAULT_PORT};
use hlz_storage::{load_hotwords, load_settings, DataPaths};
use hlz_text::{apply_dict, dedup_double};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct DoctorReport {
    pub data_root: String,
    pub config_exists: bool,
    pub hotword_count: usize,
    pub engine_url: String,
    pub engine_health: Result<String, String>,
}

/// 只读检查：不写任何文件，不改旧版数据。
pub fn doctor(paths: &DataPaths, engine_port: u16) -> DoctorReport {
    let config_exists = paths.config_file().exists();
    let hotword_count = load_hotwords(&paths.hotwords_file()).map(|w| w.len()).unwrap_or(0);
    let client = match EngineClient::from_port(engine_port) {
        Ok(c) => c,
        Err(e) => {
            return DoctorReport {
                data_root: paths.root.display().to_string(),
                config_exists,
                hotword_count,
                engine_url: format!("http://127.0.0.1:{engine_port}"),
                engine_health: Err(e.to_string()),
            };
        }
    };
    let health = client.health().map(|h| format!("ok backend={} version={} models={}", h.backend, h.version, h.models)).map_err(|e| e.to_string());
    DoctorReport {
        data_root: paths.root.display().to_string(),
        config_exists,
        hotword_count,
        engine_url: client.base(),
        engine_health: health,
    }
}

/// 对一段 16 kHz 单声道 s16le PCM 走完整后处理。
#[must_use]
pub fn postprocess_transcript(text: &str, hotwords: &[String]) -> String {
    let corrected = apply_dict(text, hotwords);
    dedup_double(&corrected)
}

/// 调用本机引擎转写一段 WAV 字节，返回原始 `text` 字段与增量片段。
pub fn transcribe_wav(wav: Vec<u8>, model: &str, language: &str, prompt: &str, port: u16) -> Result<hlz_engine::TranscriptResult, String> {
    let client = EngineClient::from_port(port).map_err(|e| e.to_string())?;
    client
        .transcribe(&TranscribeRequest { wav, model: model.to_string(), language: language.to_string(), prompt: prompt.to_string() })
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone)]
pub struct CoreSummary {
    pub settings_path: String,
    pub history_path: String,
    pub hotwords: usize,
}

pub fn summarize_paths(paths: &DataPaths) -> CoreSummary {
    CoreSummary {
        settings_path: paths.config_file().display().to_string(),
        history_path: paths.history_db().display().to_string(),
        hotwords: load_hotwords(&paths.hotwords_file()).map(|h| h.len()).unwrap_or(0),
    }
}

/// 读取配置并返回 (hotkey, autostart)；不创建/不写文件。
pub fn read_basic_settings(paths: &DataPaths) -> Result<(String, bool), String> {
    let path: &Path = &paths.config_file();
    let loaded = load_settings(path).map_err(|e| e.to_string())?;
    Ok((loaded.settings.hotkey, loaded.settings.autostart))
}

#[must_use]
pub fn default_engine_port() -> u16 {
    // Optional loopback port override for parallel/multi-user launches; the normal default stays 18477.
    std::env::var("HLZ_ENGINE_PORT")
        .ok()
        .and_then(|s| s.trim().parse::<u16>().ok())
        .filter(|p| *p > 0)
        .unwrap_or(DEFAULT_PORT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn postprocess_hotword_then_dedups() {
        let hotwords = vec!["audio.cpp".to_string()];
        let out = postprocess_transcript("audio cpp，audio cpp", &hotwords);
        assert_eq!(out, "audio.cpp");
        let mixed = postprocess_transcript("audio cpp，audio.cpp。", &hotwords);
        assert_eq!(mixed, "audio.cpp。");
    }

    #[test]
    fn postprocess_keeps_plain_sentence() {
        let out = postprocess_transcript("今天天气不错。", &[]);
        assert_eq!(out, "今天天气不错。");
    }
}
