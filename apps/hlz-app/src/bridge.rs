//! Tauri 命令桥：设置界面通过这里读写配置、历史、热词、资源、自启动与核心状态。
//! 这里不直接碰录音或引擎进程；核心服务由 `main.rs` 的后台监督线程负责。

use crate::AppCtx;
use hlz_core::runtime::ServiceShared;
use hlz_core::resources::{check_resources, embedded_manifest};
use hlz_engine::EngineClient;
use hlz_storage::{DataMode, HistoryDb, HistoryEntry};
use hlz_types::Settings;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

const MAX_HOTWORDS: usize = 40;

fn mode_name(m: DataMode) -> &'static str {
    match m {
        DataMode::LocalAppData => "local",
        DataMode::Portable => "portable",
        DataMode::Override => "override",
    }
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from))
}

fn deep_merge(base: &mut Value, incoming: &Value) {
    match (base, incoming) {
        (Value::Object(b), Value::Object(i)) => {
            for (k, v) in i {
                if v.is_null() {
                    continue;
                }
                match b.get_mut(k) {
                    Some(slot) if slot.is_object() && v.is_object() => deep_merge(slot, v),
                    _ => {
                        b.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (slot, v) => *slot = v.clone(),
    }
}

fn load_settings_value(ctx: &AppCtx) -> Result<(Settings, Vec<String>, bool), String> {
    let loaded = hlz_storage::load_settings(&ctx.paths.config_file()).map_err(|e| e.to_string())?;
    Ok((loaded.settings, loaded.warnings, loaded.created_default))
}

// ───────────────────────── 状态与控制 ─────────────────────────

#[tauri::command]
pub fn get_state(ctx: State<'_, AppCtx>) -> Value {
    let s = &ctx.shared;
    json!({
        "running": s.running.load(Ordering::SeqCst),
        "paused": s.paused.load(Ordering::SeqCst),
        "phase": s.phase_name(),
        "phaseCode": s.phase_code(),
        "engine": s.engine_name(),
        "engineCode": s.engine_code(),
        "message": s.message(),
        "lastText": s.last_text(),
        "hotkey": s.hotkey(),
    })
}

#[tauri::command]
pub fn get_settings(ctx: State<'_, AppCtx>) -> Result<Value, String> {
    let (settings, warnings, created) = load_settings_value(&ctx)?;
    let value = serde_json::to_value(&settings).map_err(|e| e.to_string())?;
    let p = &ctx.paths;
    Ok(json!({
        "settings": value,
        "warnings": warnings,
        "createdDefault": created,
        "paths": {
            "root": p.root.display().to_string(),
            "config": p.config_file().display().to_string(),
            "historyDb": p.history_db().display().to_string(),
            "hotwords": p.hotwords_file().display().to_string(),
            "models": p.models.display().to_string(),
            "logs": p.logs_dir().display().to_string(),
            "serverJson": p.server_json().display().to_string(),
        },
        "dataMode": mode_name(p.mode),
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

/// 把设置对象保存进 config.json；保留旧字段，校验热键与模式，运行中则热重载服务。
#[tauri::command]
pub fn save_settings(ctx: State<'_, AppCtx>, settings: Value) -> Result<Value, String> {
    let (current, _, _) = load_settings_value(&ctx)?;
    let mut merged = serde_json::to_value(&current).map_err(|e| e.to_string())?;
    deep_merge(&mut merged, &settings);
    let incoming: Settings = serde_json::from_value(merged.clone()).map_err(|e| format!("设置格式不正确: {e}"))?;
    hlz_platform::parse_hotkey(&incoming.hotkey)?;
    if incoming.mode.eq_ignore_ascii_case("stream") {
        return Err("当前版本只支持离线整包转写，请使用「离线」模式".to_string());
    }
    if !(0..=4096).contains(&incoming.overlay_margin) {
        return Err("提示条底部边距需在 0–4096 之间".to_string());
    }
    if !hlz_types::HISTORY_KEEP_VALUES.contains(&incoming.history_keep.as_str()) {
        return Err("历史保留期只能是 permanent / 30d / 7d / 24h".to_string());
    }
    if incoming.translate.enabled {
        if hlz_platform::vk_from_name(&incoming.translate.hotkey).is_none() {
            return Err(format!("翻译热键无法识别：{}", incoming.translate.hotkey));
        }
        let ep = incoming.translate.endpoint.trim();
        if ep.is_empty() || !(ep.starts_with("http://") || ep.starts_with("https://")) {
            return Err("翻译接口地址需以 http:// 或 https:// 开头".to_string());
        }
    }
    hlz_storage::save_settings(&ctx.paths.config_file(), &incoming).map_err(|e| e.to_string())?;
    // 设了保留期就顺手清理过期记录；保留期偏好永久时不删。
    let keep_ms: Option<i64> = match incoming.history_keep.as_str() {
        "30d" => Some(30 * 86_400_000),
        "7d" => Some(7 * 86_400_000),
        "24h" => Some(86_400_000),
        _ => None,
    };
    if let Some(ms) = keep_ms {
        let cutoff = (chrono::Local::now() - chrono::Duration::milliseconds(ms))
            .format("%Y-%m-%dT%H:%M:%S%.3f%:z")
            .to_string();
        if let Ok(db) = HistoryDb::open(&ctx.paths.history_db()) {
            let _ = db.prune_older_than(&cutoff);
        }
    }
    ctx.shared.set_hotkey(&incoming.hotkey);
    let running = ctx.shared.running.load(Ordering::SeqCst);
    if !ctx.shared.paused.load(Ordering::SeqCst) {
        ctx.shared.reload.store(true, Ordering::SeqCst);
    }
    Ok(json!({ "saved": true, "reloaded": running }))
}

#[tauri::command]
pub fn validate_hotkey(raw: String) -> Result<String, String> {
    hlz_platform::parse_hotkey(&raw)?;
    Ok(hlz_platform::normalize_hotkey(&raw))
}

pub(crate) fn apply_paused(ctx: &AppCtx, paused: bool) {
    if paused {
        ctx.shared.paused.store(true, Ordering::SeqCst);
    } else {
        ctx.shared.paused.store(false, Ordering::SeqCst);
        ctx.shared.reload.store(true, Ordering::SeqCst);
    }
    crate::tray::sync_paused(paused);
}

/// 启用/停用听写。停用会退出工作线程并释放模型；启用重新拉起。
#[tauri::command]
pub fn set_paused(ctx: State<'_, AppCtx>, paused: bool) -> Value {
    apply_paused(&ctx, paused);
    json!({ "paused": paused })
}

#[tauri::command]
pub fn toggle_dictation(ctx: State<'_, AppCtx>) -> Value {
    let now = ctx.shared.paused.load(Ordering::SeqCst);
    let target = !now;
    apply_paused(&ctx, target);
    json!({ "paused": target })
}

#[tauri::command]
pub fn reload_service(ctx: State<'_, AppCtx>) -> Value {
    ctx.shared.paused.store(false, Ordering::SeqCst);
    ctx.shared.reload.store(true, Ordering::SeqCst);
    json!({ "ok": true })
}

#[tauri::command]
pub fn hide_window(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

#[tauri::command]
pub fn win_minimize(window: tauri::WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
pub fn win_toggle_maximize(window: tauri::WebviewWindow) {
    if window.is_maximized().unwrap_or(false) {
        let _ = window.unmaximize();
    } else {
        let _ = window.maximize();
    }
}

#[tauri::command]
pub fn win_is_maximized(window: tauri::WebviewWindow) -> bool {
    window.is_maximized().unwrap_or(false)
}

/// 切换设置窗口的界面材质（`light` / `dark` / `glass`），返回实际生效的原生材质。
/// `save=true` 时把选择写进 `config.json` 的 `appearance` 扩展字段。
/// 这里不调用 `save_settings` 命令：换皮肤只动界面，不重载听写服务。
#[tauri::command]
pub fn set_appearance(
    window: tauri::WebviewWindow,
    ctx: State<'_, AppCtx>,
    style: String,
    save: Option<bool>,
) -> Value {
    let style = crate::appearance::normalize(&style);
    let mut error = String::new();
    let (native, material) = match crate::appearance::apply(&window, style) {
        Ok(material) => (true, material),
        Err(e) => {
            error = e;
            (false, "")
        }
    };
    let mut saved = false;
    if save.unwrap_or(false) {
        match hlz_storage::load_settings(&ctx.paths.config_file()).map(|l| l.settings) {
            Ok(mut s) => {
                if s.extra.get("appearance").and_then(Value::as_str) == Some(style) {
                    saved = true;
                } else {
                    s.extra
                        .insert("appearance".to_string(), Value::String(style.to_string()));
                    match hlz_storage::save_settings(&ctx.paths.config_file(), &s) {
                        Ok(()) => saved = true,
                        Err(e) => {
                            let msg = format!("材质已应用，但保存设置失败：{e}");
                            if error.is_empty() {
                                error = msg;
                            } else {
                                error.push_str("；");
                                error.push_str(&msg);
                            }
                        }
                    }
                }
            }
            Err(e) => {
                let msg = format!("材质已应用，但读取配置失败：{e}");
                if error.is_empty() {
                    error = msg;
                } else {
                    error.push_str("；");
                    error.push_str(&msg);
                }
            }
        }
    }
    json!({
        "style": style,
        "native": native,
        "material": material,
        "saved": saved,
        "error": error,
    })
}

#[tauri::command]
pub fn quit_app(app: AppHandle, ctx: State<'_, AppCtx>) {
    ctx.shared.quit.store(true, Ordering::SeqCst);
    app.exit(0);
}

// ───────────────────────── 历史 / 用量 ─────────────────────────

fn open_db(ctx: &AppCtx) -> Result<HistoryDb, String> {
    HistoryDb::open(&ctx.paths.history_db()).map_err(|e| e.to_string())
}

fn entry_json(e: &HistoryEntry) -> Value {
    json!({
        "id": e.id,
        "ts": e.ts,
        "text": e.text,
        "mode": e.mode,
        "ms": e.ms,
        "chars": e.chars,
    })
}

#[tauri::command]
pub async fn list_history(ctx: State<'_, AppCtx>, limit: i64, offset: i64) -> Result<Value, String> {
    let path = ctx.paths.history_db();
    let limit = limit.clamp(1, 500);
    let offset = offset.max(0);
    tauri::async_runtime::spawn_blocking(move || {
        let db = HistoryDb::open(&path).map_err(|e| e.to_string())?;
        let total = db.count().map_err(|e| e.to_string())?;
        let items: Vec<Value> = db
            .recent_page(limit, offset)
            .map_err(|e| e.to_string())?
            .iter()
            .map(entry_json)
            .collect();
        Ok(json!({ "items": items, "total": total }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn delete_history(ctx: State<'_, AppCtx>, id: i64) -> Result<Value, String> {
    let path = ctx.paths.history_db();
    tauri::async_runtime::spawn_blocking(move || {
        let db = HistoryDb::open(&path).map_err(|e| e.to_string())?;
        let deleted = db.delete(id).map_err(|e| e.to_string())?;
        Ok(json!({ "deleted": deleted }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn clear_history(ctx: State<'_, AppCtx>) -> Result<Value, String> {
    let path = ctx.paths.history_db();
    tauri::async_runtime::spawn_blocking(move || {
        let db = HistoryDb::open(&path).map_err(|e| e.to_string())?;
        let removed = db.clear().map_err(|e| e.to_string())?;
        Ok(json!({ "removed": removed }))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn csv_escape(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

/// 导出全部历史为 CSV（表头与旧版一致：时间,文本,模式,毫秒）。不传路径则写到数据目录的 exports/。
#[tauri::command]
pub async fn export_history(ctx: State<'_, AppCtx>, path: Option<String>) -> Result<Value, String> {
    let db_path = ctx.paths.history_db();
    let root = ctx.paths.root.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = HistoryDb::open(&db_path).map_err(|e| e.to_string())?;
        let total = db.count().map_err(|e| e.to_string())?;
        let mut lines = String::new();
        lines.push_str("时间,文本,模式,毫秒\r\n");
        let mut offset = 0i64;
        let mut rows = 0i64;
        loop {
            // recent_page 是倒序；按页取出后反转拼接成正序（旧版按 id 升序导出）。
            let mut page = db.recent_page(500, offset).map_err(|e| e.to_string())?;
            if page.is_empty() {
                break;
            }
            page.reverse();
            for e in &page {
                lines.push_str(&format!("{},{},{},{}\r\n", e.ts, csv_escape(&e.text), csv_escape(&e.mode), e.ms));
                rows += 1;
            }
            offset += 500;
            if offset >= total {
                break;
            }
        }
        let target: PathBuf = match path.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
            Some(p) => {
                let mut pb = PathBuf::from(p);
                if pb.extension().is_none() {
                    pb.set_extension("csv");
                }
                pb
            }
            None => {
                let dir = root.join("exports");
                std::fs::create_dir_all(&dir).map_err(|e| format!("创建导出目录失败: {e}"))?;
                dir.join(format!("话痨熊历史-{}.csv", chrono::Local::now().format("%Y%m%d-%H%M%S")))
            }
        };
        if let Some(parent) = target.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
            }
        }
        // UTF-8 BOM：Excel 直接双击打开时中文不乱码。
        let mut bytes = vec![0xEFu8, 0xBB, 0xBF];
        bytes.extend_from_slice(lines.as_bytes());
        std::fs::write(&target, bytes).map_err(|e| format!("写入导出文件失败: {e}"))?;
        Ok(json!({ "path": target.display().to_string(), "rows": rows }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_usage(ctx: State<'_, AppCtx>) -> Result<Value, String> {
    let path = ctx.paths.history_db();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    tauri::async_runtime::spawn_blocking(move || {
        let db = HistoryDb::open(&path).map_err(|e| e.to_string())?;
        let stats = db.daily_stats().map_err(|e| e.to_string())?;
        let mut total_chars = 0i64;
        let mut total_count = 0i64;
        let mut total_ms = 0i64;
        let mut today_chars = 0i64;
        let mut today_count = 0i64;
        let mut days = 0i64;
        let mut first: Option<String> = None;
        let mut daily = Vec::new();
        for (date, count, chars, ms) in stats {
            total_chars += chars;
            total_count += count;
            total_ms += ms;
            if date == today {
                today_chars += chars;
                today_count += count;
            }
            if count > 0 {
                days += 1;
                if first.is_none() {
                    first = Some(date.clone());
                }
            }
            daily.push(json!({ "date": date, "count": count, "chars": chars, "ms": ms }));
        }
        Ok(json!({
            "todayChars": today_chars,
            "todayCount": today_count,
            "totalChars": total_chars,
            "totalCount": total_count,
            "totalMs": total_ms,
            "days": days,
            "first": first,
            "daily": daily,
            "today": today,
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

// ───────────────────────── 热词 ─────────────────────────

fn clean_word(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches(|c: char| {
        c.is_whitespace() || matches!(c, '-' | '*' | '•' | '·' | '"' | '\'' | '“' | '”' | '‘' | '’' | '「' | '」' | ',' | '，' | '、' | ';' | '；')
    });
    if trimmed.is_empty() {
        return None;
    }
    let count = trimmed.chars().count();
    if count > 48 {
        return None;
    }
    let meaningful = trimmed.chars().any(|c| c.is_alphanumeric());
    if !meaningful {
        return None;
    }
    Some(trimmed.to_string())
}

fn normalize_words(words: &[String]) -> (Vec<String>, usize) {
    let mut out: Vec<String> = Vec::new();
    let mut dropped = 0usize;
    for raw in words {
        match clean_word(raw) {
            Some(w) => {
                if out.iter().any(|e| e.eq_ignore_ascii_case(&w)) {
                    continue;
                }
                if out.len() >= MAX_HOTWORDS {
                    dropped += 1;
                    continue;
                }
                out.push(w);
            }
            None => dropped += 1,
        }
    }
    (out, dropped)
}

#[tauri::command]
pub fn get_hotwords(ctx: State<'_, AppCtx>) -> Value {
    let words = hlz_storage::load_hotwords(&ctx.paths.hotwords_file()).unwrap_or_default();
    json!({ "words": words, "max": MAX_HOTWORDS })
}

#[tauri::command]
pub fn save_hotwords(ctx: State<'_, AppCtx>, words: Vec<String>) -> Result<Value, String> {
    let (clean, dropped) = normalize_words(&words);
    hlz_storage::save_hotwords(&ctx.paths.hotwords_file(), &clean).map_err(|e| e.to_string())?;
    if ctx.shared.running.load(Ordering::SeqCst) {
        ctx.shared.reload.store(true, Ordering::SeqCst);
    }
    Ok(json!({ "words": clean, "dropped": dropped, "max": MAX_HOTWORDS }))
}

// ───────────────────────── 资源 / 引擎 / 诊断 ─────────────────────────

#[tauri::command]
pub async fn list_resources(ctx: State<'_, AppCtx>, hash: bool) -> Result<Value, String> {
    let paths = ctx.paths.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let manifest = embedded_manifest()?;
        let plan = hlz_platform::gpu::cached_plan();
        let mut statuses = check_resources(&manifest, &paths, exe_dir().as_deref(), None, None, hash);
        // 只展示本机显卡推荐的那一种引擎；其它构建即使缺失也不算资源异常。
        statuses.retain(|s| s.kind != "engine" || s.id == plan.engine_id);
        let all_ok = statuses.iter().all(|s| s.ok);
        // 当前实际会被引擎加载的模型：用户点选且已校验通过的那个；没选过就按清单顺序取第一个可用模型。
        let selected = hlz_storage::load_settings(&paths.config_file())
            .ok()
            .map(|l| l.settings.active_model.trim().to_string())
            .unwrap_or_default();
        let model_ok = |id: &str| statuses.iter().any(|s| s.kind == "model" && s.id == id && s.ok);
        let active_model = if selected.is_empty() {
            manifest.models.iter().find(|m| model_ok(&m.id)).map(|m| m.id.clone()).unwrap_or_default()
        } else if model_ok(&selected) {
            selected
        } else {
            String::new()
        };
        let models: Vec<Value> = manifest
            .models
            .iter()
            .map(|m| json!({ "id": m.id, "label": m.label, "file": m.file, "bytes": m.bytes, "sha256": m.sha256, "url": m.url }))
            .collect();
        let engines: Vec<Value> = manifest
            .engines
            .iter()
            .filter(|e| e.id == plan.engine_id)
            .map(|e| {
                json!({
                    "id": e.id, "label": plan.label, "backend": plan.backend, "file": e.file, "bytes": e.bytes,
                    "archiveBytes": e.archive_bytes + e.cudart_bytes,
                })
            })
            .collect();
        Ok(json!({
            "allOk": all_ok,
            "hashed": hash,
            "items": statuses,
            "models": models,
            "engines": engines,
            "activeModel": active_model,
            "gpu": plan,
            "modelDir": paths.models.display().to_string(),
            "engineDir": paths.root.join("backends").display().to_string(),
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 下载单个模型到当前数据根的 models 目录（curl 续传 + 体积与 sha256 校验，成功才改名）。
/// 这是耗时命令：界面端在等待期间立即重新拉取 list_resources 显示 `.part` 体积即可看到进度。
#[tauri::command]
pub async fn download_model(ctx: State<'_, AppCtx>, id: String) -> Result<Value, String> {
    let paths = ctx.paths.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let manifest = embedded_manifest()?;
        let Some(asset) = manifest.models.iter().find(|m| m.id == id) else {
            return Err(format!("模型清单里没有这个条目: {id}"));
        };
        hlz_core::resources::fetch_model(asset, &paths.models).map(|p| json!({ "path": p.display().to_string(), "id": id }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 下载并安装本机推荐的语音引擎（官方 zip → 解压 → 校验 exe → 放到 backends/ 下）。
/// 不传 id、传错 id、或清单里没有的条目一律拒绝；成功后通知后台监督线程重启用新引擎。
#[tauri::command]
pub async fn download_engine(ctx: State<'_, AppCtx>, id: String) -> Result<Value, String> {
    let paths = ctx.paths.clone();
    let shared = ctx.shared.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let manifest = embedded_manifest()?;
        let plan = hlz_platform::gpu::cached_plan();
        let Some(asset) = manifest.engines.iter().find(|e| e.id == id) else {
            return Err(format!("资源清单里没有这个引擎: {id}"));
        };
        if asset.id != plan.engine_id {
            return Err(format!("本机显卡推荐 {}，只会下载推荐的引擎", plan.label));
        }
        let exe = hlz_core::resources::fetch_engine(asset, &paths.root.join("backends"))?;
        shared.reload.store(true, Ordering::SeqCst);
        Ok(json!({ "id": id, "path": exe.display().to_string() }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 读推荐引擎的安装/下载进度（已解压就绪、正在下载的 zip 字节数）。
#[tauri::command]
pub async fn engine_progress(ctx: State<'_, AppCtx>, id: String) -> Result<Value, String> {
    let paths = ctx.paths.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let manifest = embedded_manifest()?;
        let Some(asset) = manifest.engines.iter().find(|e| e.id == id) else {
            return Ok(json!({ "id": id, "found": false }));
        };
        let p = hlz_core::resources::engine_progress(asset, &paths.root.join("backends"));
        let mut v = serde_json::to_value(p).map_err(|e| e.to_string())?;
        if let Some(obj) = v.as_object_mut() {
            obj.insert("found".into(), json!(true));
        }
        Ok(v)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 读某个模型当前的落盘进度：最终文件 / .part 文件的体积。
#[tauri::command]
pub async fn model_progress(ctx: State<'_, AppCtx>, id: String) -> Result<Value, String> {
    let paths = ctx.paths.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let manifest = embedded_manifest()?;
        let Some(m) = manifest.models.iter().find(|m| m.id == id) else {
            return Ok(json!({ "id": id, "found": false }));
        };
        let dest = paths.models.join(&m.file);
        let part = dest.with_extension(format!("{}.part", dest.extension().and_then(|e| e.to_str()).unwrap_or("bin")));
        let dest_len = std::fs::metadata(&dest).ok().map(|md| md.len());
        let part_len = std::fs::metadata(&part).ok().map(|md| md.len());
        let done = dest_len == Some(m.bytes);
        let downloaded = if done { m.bytes } else { part_len.unwrap_or(0) };
        Ok(json!({
            "id": id, "found": true, "bytes": m.bytes, "destBytes": dest_len, "partBytes": part_len,
            "downloaded": downloaded, "done": done, "path": dest.display().to_string(),
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn engine_health(ctx: State<'_, AppCtx>) -> Result<Value, String> {
    let port = ctx.port;
    tauri::async_runtime::spawn_blocking(move || match EngineClient::from_port(port) {
        Ok(client) => match client.health() {
            Ok(h) => Ok(json!({ "ok": true, "backend": h.backend, "version": h.version, "models": h.models, "port": port })),
            Err(e) => Ok(json!({ "ok": false, "error": e.to_string(), "port": port })),
        },
        Err(e) => Ok(json!({ "ok": false, "error": e.to_string(), "port": port })),
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn diagnose(ctx: State<'_, AppCtx>) -> Result<Value, String> {
    let paths = ctx.paths.clone();
    let port = ctx.port;
    tauri::async_runtime::spawn_blocking(move || {
        let report = hlz_core::doctor(&paths, port);
        let manifest = embedded_manifest();
        let plan = hlz_platform::gpu::cached_plan();
        let (res_ok, res_items) = match manifest {
            Ok(m) => {
                let mut statuses = check_resources(&m, &paths, exe_dir().as_deref(), None, None, false);
                statuses.retain(|s| s.kind != "engine" || s.id == plan.engine_id);
                (statuses.iter().all(|s| s.ok), statuses)
            }
            Err(_) => (false, Vec::new()),
        };
        let (health_ok, health_msg) = match report.engine_health {
            Ok(s) => (true, s),
            Err(e) => (false, e),
        };
        Ok(json!({
            "dataRoot": report.data_root,
            "configExists": report.config_exists,
            "hotwordCount": report.hotword_count,
            "engineUrl": report.engine_url,
            "engineOk": health_ok,
            "engineHealth": health_msg,
            "resourcesOk": res_ok,
            "resources": res_items,
            "serverJsonExists": paths.server_json().exists(),
            "logsDir": paths.logs_dir().display().to_string(),
            "historyDb": paths.history_db().display().to_string(),
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

// ───────────────────────── 自启动（HKCU\...\Run）─────────────────────────

const AUTOSTART_ARG: &str = "--autostart";

fn autostart_status() -> Result<Value, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_str = exe.display().to_string();
    let ours = hlz_platform::win::run_value(hlz_platform::win::AUTOSTART_VALUE)?;
    let legacy = hlz_platform::win::run_value(hlz_platform::win::LEGACY_AUTOSTART_VALUE)?;
    let expected = format!("\"{exe_str}\" {AUTOSTART_ARG}");
    let enabled = ours.as_deref() == Some(expected.as_str());
    let stale = ours.clone().filter(|c| !enabled);
    Ok(json!({
        "enabled": enabled,
        "ours": ours,
        "stale": stale,
        "legacy": legacy,
        "valueName": hlz_platform::win::AUTOSTART_VALUE,
        "legacyValueName": hlz_platform::win::LEGACY_AUTOSTART_VALUE,
        "exe": exe_str,
        "expected": expected,
    }))
}

#[tauri::command]
pub fn get_autostart_status() -> Result<Value, String> {
    autostart_status()
}

/// 写入或删除本程序的开机自启动项；同时把 autostart 写进 config.json 保持一致。
#[tauri::command]
pub fn set_autostart(ctx: State<'_, AppCtx>, enabled: bool) -> Result<Value, String> {
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let command = format!("\"{}\" {AUTOSTART_ARG}", exe.display());
        hlz_platform::win::set_run_value(hlz_platform::win::AUTOSTART_VALUE, &command)?;
    } else {
        hlz_platform::win::delete_run_value(hlz_platform::win::AUTOSTART_VALUE)?;
    }
    if let Ok((mut s, _, _)) = load_settings_value(&ctx) {
        s.autostart = enabled;
        let _ = hlz_storage::save_settings(&ctx.paths.config_file(), &s);
    }
    autostart_status()
}

/// 只在用户明确点击时，删除旧版 Python 客户端留下的自启动值 `话痨熊`。
#[tauri::command]
pub fn remove_legacy_autostart() -> Result<Value, String> {
    hlz_platform::win::delete_run_value(hlz_platform::win::LEGACY_AUTOSTART_VALUE)?;
    autostart_status()
}

/// 后端补合并一份设置并返回最终值（前端保存后用来刷新界面）。
#[tauri::command]
pub fn effective_settings(ctx: State<'_, AppCtx>) -> Result<Value, String> {
    let (s, _, _) = load_settings_value(&ctx)?;
    let mut v: Value = serde_json::to_value(&s).map_err(|e| e.to_string())?;
    if let Some(obj) = v.as_object_mut() {
        obj.insert("_defaults".into(), serde_json::to_value(Settings::default()).unwrap_or(Value::Null));
    }
    Ok(v)
}

/// 测试本机（或局域网的）OpenAI 兼容翻译接口，返回模型回复的前几个字。
#[tauri::command]
pub async fn test_translate(endpoint: String, model: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        hlz_core::translate::test_connection(endpoint.trim(), model.trim())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// 弹系统文件选择框挑一个 WAV 提示音；取消返回 None。
#[tauri::command]
pub fn pick_sound_file() -> Option<String> {
    hlz_platform::desktop::pick_wav_file(0)
}

/// 试听一段提示音（异步、不阻塞）。文件不存在或为空返回 false。
#[tauri::command]
pub fn preview_sound(path: String) -> bool {
    let p = path.trim();
    if p.is_empty() || !std::path::Path::new(p).is_file() {
        return false;
    }
    hlz_platform::desktop::play_wav_async(p)
}

#[tauri::command]
pub fn stop_preview_sound() {
    hlz_platform::desktop::stop_sound();
}
