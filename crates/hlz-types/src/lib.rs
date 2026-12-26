//! 话痨熊 Rust 重构的共享数据契约：设置、转写结果与错误码。

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fmt;

/// 设置默认值对齐旧版 `dictate.py` / `ui.py` 的出厂配置。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub hotkey: String,
    pub trigger_mode: String,
    pub hotkey_mode: String,
    pub language: String,
    pub mode: String,
    pub model: String,
    pub stream_model: String,
    pub inject: String,
    pub overlay: bool,
    pub overlay_margin: i32,
    pub realtime_preview: bool,
    pub sound_enabled: bool,
    pub sound: SoundSettings,
    pub mute: MuteSettings,
    pub agc: bool,
    pub history_keep: String,
    pub translate: TranslateSettings,
    pub pill_style: String,
    pub autostart: bool,
    /// 界面语言：`zh`（默认）或 `en`。
    pub ui_language: String,
    /// 用户点选的识别模型 id；空串表示按清单顺序自动选第一个可用模型。
    pub active_model: String,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MuteSettings {
    pub enabled: bool,
    pub mode: String,
}

impl Default for MuteSettings {
    fn default() -> Self {
        Self { enabled: true, mode: "system".into() }
    }
}

/// 录音开始 / 结束提示音（WAV 路径，空串表示不播放）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SoundSettings {
    pub start: String,
    pub finish: String,
}

/// 听写完自动翻译成目标语言（OpenAI 兼容的 chat/completions 接口）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TranslateSettings {
    pub enabled: bool,
    pub hotkey: String,
    pub target: String,
    pub endpoint: String,
    pub model: String,
}

impl Default for TranslateSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            hotkey: "rshift".into(),
            target: "英语".into(),
            endpoint: "http://127.0.0.1:1234/v1/chat/completions".into(),
            model: String::new(),
        }
    }
}

/// 历史自动清理的合法取值（旧版 `store.py` 的 KEEPS）。
pub const HISTORY_KEEP_VALUES: [&str; 4] = ["permanent", "30d", "7d", "24h"];

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: "ctrl+shift+F9".into(),
            trigger_mode: "click".into(),
            hotkey_mode: "toggle".into(),
            language: "Chinese".into(),
            mode: "offline".into(),
            model: "r2t2-asr".into(),
            stream_model: "r2t2-asr-stream".into(),
            inject: "type".into(),
            overlay: true,
            overlay_margin: 96,
            realtime_preview: false,
            sound_enabled: false,
            sound: SoundSettings::default(),
            mute: MuteSettings::default(),
            agc: true,
            history_keep: "permanent".into(),
            translate: TranslateSettings::default(),
            pill_style: "glass-dark".into(),
            autostart: false,
            ui_language: "zh".into(),
            active_model: String::new(),
            extra: Map::new(),
        }
    }
}

impl Settings {
    /// 校验可枚举字段；非法值回退默认并返回警告，未知字段保留。
    #[must_use]
    pub fn sanitized(mut self) -> (Self, Vec<String>) {
        let mut warnings = Vec::new();
        let default = Self::default();
        if !matches!(self.mode.as_str(), "offline" | "stream") {
            warnings.push(format!("invalid mode `{}`, fallback to `offline`", self.mode));
            self.mode = default.mode;
        }
        // 对外只保留两种输出风格：type = 短句（直接打字）、clipboard = 长句（剪贴板粘贴）
        if !matches!(self.inject.as_str(), "type" | "clipboard") {
            warnings.push(format!("invalid inject `{}`, fallback to `type`", self.inject));
            self.inject = default.inject;
        }
        if !matches!(self.hotkey_mode.as_str(), "toggle" | "hold") {
            warnings.push(format!("invalid hotkey_mode `{}`, fallback to `toggle`", self.hotkey_mode));
            self.hotkey_mode = default.hotkey_mode;
        }
        if !(0..=4096).contains(&self.overlay_margin) {
            warnings.push("overlay_margin out of range, fallback to 96".into());
            self.overlay_margin = default.overlay_margin;
        }
        if self.hotkey.trim().is_empty() {
            warnings.push("empty hotkey, fallback to ctrl+shift+F9".into());
            self.hotkey = default.hotkey;
        }
        if !HISTORY_KEEP_VALUES.contains(&self.history_keep.as_str()) {
            warnings.push(format!("invalid history_keep `{}`, fallback to `permanent`", self.history_keep));
            self.history_keep = default.history_keep;
        }
        if self.translate.endpoint.trim().is_empty() {
            self.translate.endpoint = default.translate.endpoint;
        }
        if self.translate.target.trim().is_empty() {
            self.translate.target = default.translate.target;
        }
        if !matches!(self.ui_language.as_str(), "zh" | "en") {
            warnings.push(format!("invalid ui_language `{}`, fallback to `zh`", self.ui_language));
            self.ui_language = default.ui_language;
        }
        self.active_model = self.active_model.trim().to_string();
        (self, warnings)
    }
}

/// 转写结果：文本 + 使用的时间与模式，写入历史时用。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transcript {
    pub text: String,
    pub mode: String,
    pub ms: i64,
}

/// 统一错误码，UI 与日志只依赖这些码，不依赖引擎原文措辞。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    EngineUnreachable,
    EngineHttpError,
    EngineBadResponse,
    AudioTooShort,
    AudioSilent,
    RecordLimit,
    Cancelled,
    InjectFailed,
    StorageFailed,
    InvalidInput,
}

impl ErrorCode {
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::EngineUnreachable => "ENGINE_UNREACHABLE",
            Self::EngineHttpError => "ENGINE_HTTP_ERROR",
            Self::EngineBadResponse => "ENGINE_BAD_RESPONSE",
            Self::AudioTooShort => "AUDIO_TOO_SHORT",
            Self::AudioSilent => "AUDIO_SILENT",
            Self::RecordLimit => "RECORD_LIMIT",
            Self::Cancelled => "CANCELLED",
            Self::InjectFailed => "INJECT_FAILED",
            Self::StorageFailed => "STORAGE_FAILED",
            Self::InvalidInput => "INVALID_INPUT",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_legacy() {
        let s = Settings::default();
        assert_eq!(s.hotkey, "ctrl+shift+F9");
        assert_eq!(s.inject, "type");
        assert_eq!(s.language, "Chinese");
        assert!(!s.autostart);
        assert!(s.mute.enabled);
        assert!(s.sound_enabled == false);
    }

    #[test]
    fn unknown_fields_are_preserved() {
        let raw = r#"{"hotkey":"rctrl","future_field":42}"#;
        let (s, warnings) = serde_json::from_str::<Settings>(raw).unwrap().sanitized();
        assert!(warnings.is_empty());
        assert_eq!(s.hotkey, "rctrl");
        assert_eq!(s.extra.get("future_field").and_then(Value::as_i64), Some(42));
        let back = serde_json::to_value(&s).unwrap();
        assert_eq!(back["future_field"], 42);
    }

    #[test]
    fn invalid_values_fall_back_with_warnings() {
        let raw = r#"{"mode":"cloud","inject":"shell","overlay_margin":99999}"#;
        let (s, warnings) = serde_json::from_str::<Settings>(raw).unwrap().sanitized();
        assert_eq!(warnings.len(), 3);
        assert_eq!(s.mode, "offline");
        assert_eq!(s.inject, "type");
        assert_eq!(s.overlay_margin, 96);
    }

    #[test]
    fn legacy_print_inject_falls_back_to_type() {
        let raw = r#"{"inject":"print"}"#;
        let (s, warnings) = serde_json::from_str::<Settings>(raw).unwrap().sanitized();
        assert_eq!(warnings.len(), 1);
        assert_eq!(s.inject, "type");
    }

    #[test]
    fn dictation_helpers_default_like_legacy() {
        let s = Settings::default();
        assert!(s.agc);
        assert_eq!(s.history_keep, "permanent");
        assert!(s.sound.start.is_empty());
        assert!(!s.translate.enabled);
        assert_eq!(s.translate.hotkey, "rshift");
        assert_eq!(s.translate.target, "英语");
        assert_eq!(s.translate.endpoint, "http://127.0.0.1:1234/v1/chat/completions");
        // 旧版配置里没有这些键 → 走默认值，不产生警告。
        let (parsed, warnings) = serde_json::from_str::<Settings>(r#"{"hotkey":"rctrl"}"#).unwrap().sanitized();
        assert!(warnings.is_empty());
        assert!(parsed.agc && parsed.history_keep == "permanent" && !parsed.translate.enabled);
    }

    #[test]
    fn invalid_history_keep_falls_back() {
        let (s, warnings) = Settings { history_keep: "90d".into(), ..Settings::default() }.sanitized();
        assert_eq!(s.history_keep, "permanent");
        assert_eq!(warnings.len(), 1);
        let (s, _) = Settings { history_keep: "24h".into(), ..Settings::default() }.sanitized();
        assert_eq!(s.history_keep, "24h");
    }
}
