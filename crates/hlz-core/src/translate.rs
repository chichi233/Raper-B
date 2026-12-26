//! 翻译：把选中的文本发给本机 / 任意 OpenAI 兼容的聊天接口。
//! 纯函数负责拼请求、解析响应；联网走 [hlz_platform::desktop::http_post_json]。

use hlz_types::TranslateSettings;
use serde_json::{json, Value};

/// 默认的占位模型名（LM Studio 之类的本地服务不校验 model）。
const FALLBACK_MODEL: &str = "local-model";

/// 目标语言的中文名保留在提示词里；同时接受 "en" / "英语" 形式。
pub fn target_label(target: &str) -> String {
    match target.trim() {
        "en" | "英语" | "英文" | "English" => "英语".to_string(),
        "ja" | "日语" | "日文" | "日本語" => "日语".to_string(),
        "ko" | "韩语" | "韩文" | "한국어" => "韩语".to_string(),
        "zh" | "zh-CN" | "中文" | "简体中文" => "简体中文".to_string(),
        other => other.to_string(),
    }
}

/// 把用户填的地址补全成 chat/completions 端点：支持只填基址（…/v1）或完整地址。
pub fn resolve_endpoint(endpoint: &str) -> String {
    let url = endpoint.trim().trim_end_matches('/');
    if url.is_empty() {
        return String::new();
    }
    if url.ends_with("/chat/completions") || url.ends_with("/completions") {
        return url.to_string();
    }
    if url.ends_with("/v1") {
        return format!("{url}/chat/completions");
    }
    url.to_string()
}

#[must_use]
pub fn build_request_body(model: &str, target: &str, text: &str) -> String {
    let model = if model.trim().is_empty() { FALLBACK_MODEL } else { model.trim() };
    let lang = target_label(target);
    let system = format!(
        "你是翻译。把用户输入的内容翻译成{lang}，只输出译文本身，不要解释、不要加引号或前后缀。"
    );
    json!({
        "model": model,
        "temperature": 0,
        "stream": false,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": text}
        ]
    })
    .to_string()
}

/// 测试连接用的最小请求。
#[must_use]
pub fn build_probe_body(model: &str) -> String {
    let model = if model.trim().is_empty() { FALLBACK_MODEL } else { model.trim() };
    json!({
        "model": model,
        "temperature": 0,
        "stream": false,
        "max_tokens": 24,
        "messages": [{"role": "user", "content": "只回复四个字：连接正常"}]
    })
    .to_string()
}

/// 从 OpenAI 兼容响应里取 `choices[0].message.content`（也容忍 `choices[0].text`）。
pub fn parse_chat_content(body: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(body).map_err(|_| "接口返回的不是合法 JSON".to_string())?;
    if let Some(err) = v.get("error") {
        let msg = err.get("message").and_then(Value::as_str).unwrap_or("未知错误");
        return Err(format!("接口报错：{msg}"));
    }
    let content = v
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .or_else(|| v.pointer("/choices/0/text").and_then(Value::as_str))
        .unwrap_or("");
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Err("接口返回了空译文".to_string());
    }
    Ok(trimmed.to_string())
}

/// 从 HTTP 状态 + 响应体里提炼译文或可读错误。
pub fn interpret_response(status: u16, body: &str) -> Result<String, String> {
    if !(200..300).contains(&status) {
        let detail = serde_json::from_str::<Value>(body)
            .ok()
            .and_then(|v| v.pointer("/error/message").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_else(|| body.trim().chars().take(120).collect());
        return Err(if detail.is_empty() {
            format!("翻译接口返回 HTTP {status}")
        } else {
            format!("翻译接口返回 HTTP {status}：{detail}")
        });
    }
    parse_chat_content(body)
}

/// 把一段文字翻译成 `target` 指定的语言。超时 20 秒。
pub fn translate_text(settings: &TranslateSettings, text: &str) -> Result<String, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("没有可翻译的文字".to_string());
    }
    #[cfg(windows)]
    {
        let endpoint = resolve_endpoint(&settings.endpoint);
        if endpoint.is_empty() {
            return Err("还没有填写翻译接口地址".to_string());
        }
        let body = build_request_body(&settings.model, &settings.target, trimmed);
        let (status, resp) = hlz_platform::desktop::http_post_json(&endpoint, &body, 20_000)?;
        interpret_response(status, &resp)
    }
    #[cfg(not(windows))]
    {
        let _ = (settings, trimmed);
        Err("翻译目前只在 Windows 上可用".to_string())
    }
}

/// “测试连接”按钮：发一句问候，返回接口的答复（截断到 40 字）。
pub fn test_connection(endpoint: &str, model: &str) -> Result<String, String> {
    #[cfg(windows)]
    {
        let endpoint = resolve_endpoint(endpoint);
        if endpoint.is_empty() {
            return Err("还没有填写翻译接口地址".to_string());
        }
        let body = build_probe_body(model);
        let (status, resp) = hlz_platform::desktop::http_post_json(&endpoint, &body, 10_000)?;
        let reply = interpret_response(status, &resp)?;
        Ok(reply.chars().take(40).collect())
    }
    #[cfg(not(windows))]
    {
        let _ = (endpoint, model);
        Err("翻译目前只在 Windows 上可用".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> TranslateSettings {
        TranslateSettings {
            enabled: true,
            hotkey: "rshift".to_string(),
            target: "英语".to_string(),
            endpoint: "http://127.0.0.1:1234/v1/chat/completions".to_string(),
            model: "qwen".to_string(),
        }
    }

    #[test]
    fn request_body_has_system_and_user_messages() {
        let body = build_request_body("qwen", "日语", "你好");
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["model"], "qwen");
        assert_eq!(v["messages"][0]["role"], "system");
        assert!(v["messages"][0]["content"].as_str().unwrap().contains("日语"));
        assert_eq!(v["messages"][1]["content"], "你好");
        assert_eq!(v["stream"], false);
    }

    #[test]
    fn empty_model_falls_back() {
        let v: Value = serde_json::from_str(&build_request_body("", "英语", "hi")).unwrap();
        assert_eq!(v["model"], "local-model");
    }

    #[test]
    fn endpoint_is_completed_from_v1_base() {
        assert_eq!(resolve_endpoint("http://127.0.0.1:1234/v1/"), "http://127.0.0.1:1234/v1/chat/completions");
        assert_eq!(resolve_endpoint("http://127.0.0.1:1234/v1"), "http://127.0.0.1:1234/v1/chat/completions");
        assert_eq!(resolve_endpoint("http://127.0.0.1:1/v1/chat/completions"), "http://127.0.0.1:1/v1/chat/completions");
        assert_eq!(resolve_endpoint("  "), "");
    }

    #[test]
    fn parse_content_variants() {
        let ok = r#"{"choices":[{"message":{"role":"assistant","content":" Hello world "}}]}"#;
        assert_eq!(parse_chat_content(ok).unwrap(), "Hello world");
        let legacy = r#"{"choices":[{"text":"こんにちは"}]}"#;
        assert_eq!(parse_chat_content(legacy).unwrap(), "こんにちは");
        let err = r#"{"error":{"message":"model not found"}}"#;
        assert!(parse_chat_content(err).unwrap_err().contains("model not found"));
        assert!(parse_chat_content(r#"{"choices":[{"message":{"content":"  "}}]}"#).is_err());
        assert!(parse_chat_content("not json").is_err());
    }

    #[test]
    fn http_error_is_reported_with_message() {
        let e = interpret_response(404, r#"{"error":{"message":"No models loaded"}}"#).unwrap_err();
        assert!(e.contains("404") && e.contains("No models loaded"));
        let e = interpret_response(502, "<html>bad gateway</html>").unwrap_err();
        assert!(e.contains("502"));
        assert_eq!(
            interpret_response(200, r#"{"choices":[{"message":{"content":"你好"}}]}"#).unwrap(),
            "你好"
        );
    }

    #[test]
    fn target_labels_cover_common_values() {
        assert_eq!(target_label("en"), "英语");
        assert_eq!(target_label("日语"), "日语");
        assert_eq!(target_label(" 繁體中文 "), "繁體中文");
    }

    #[test]
    fn translate_text_rejects_empty_input() {
        assert!(translate_text(&cfg(), "   ").is_err());
    }

    #[test]
    fn probe_body_is_small() {
        let v: Value = serde_json::from_str(&build_probe_body("")).unwrap();
        assert_eq!(v["model"], "local-model");
        assert_eq!(v["max_tokens"], 24);
    }
}
