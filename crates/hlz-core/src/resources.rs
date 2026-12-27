//! 运行资源清单：引擎后端与模型的校验、解析、按需下载。
//!
//! 清单随源码内嵌（`src/resources/manifest.json`）；实际路径按候选根目录解析，
//! 兼容新目录、安装包目录与旧便携版目录。

use hlz_storage::DataPaths;
use flate2::read::DeflateDecoder;
use flate2::Crc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

/// 内嵌的默认清单。
pub const MANIFEST_JSON: &str = include_str!("../../../resources/manifest.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub generated: String,
    pub engines: Vec<EngineAsset>,
    pub models: Vec<ModelAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineAsset {
    pub id: String,
    pub label: String,
    /// 校验通过后的最终可执行文件，相对引擎根（如 `bin-vulkan/audiocpp_server.exe`）。
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
    /// 官方 release 的扁平 zip；下载后整包解压到该 exe 所在目录。
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub archive_bytes: u64,
    #[serde(default)]
    pub archive_sha256: String,
    /// CUDA 构建需要额外的 cudart 包，同样解压到 exe 所在目录。
    #[serde(default)]
    pub cudart_url: String,
    #[serde(default)]
    pub cudart_bytes: u64,
    #[serde(default)]
    pub cudart_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelAsset {
    pub id: String,
    pub label: String,
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
    pub url: String,
}

/// 单个资源的检查结果。
#[derive(Debug, Clone, Serialize)]
pub struct AssetStatus {
    pub kind: String,
    pub id: String,
    pub label: String,
    pub path: String,
    pub expected_bytes: u64,
    pub present: bool,
    pub actual_bytes: Option<u64>,
    pub size_ok: bool,
    /// `None` 表示未做哈希校验（文件缺失或 `--no-hash`）。
    pub sha256_ok: Option<bool>,
    pub ok: bool,
}

impl AssetStatus {
    #[must_use]
    pub fn summary(&self) -> String {
        let state = if self.ok { "OK" } else if !self.present { "MISSING" } else if !self.size_ok { "SIZE_MISMATCH" } else { "HASH_MISMATCH" };
        format!(
            "{:<6} {:<14} {state:<13} expected={} actual={} sha256={} {}",
            self.kind,
            self.id,
            self.expected_bytes,
            self.actual_bytes.map_or_else(|| "-".to_string(), |n| n.to_string()),
            self.sha256_ok.map_or("-", |b| if b { "ok" } else { "bad" }),
            self.path
        )
    }
}

#[must_use]
pub fn parse_manifest(json: &str) -> Result<Manifest, String> {
    serde_json::from_str::<Manifest>(json).map_err(|e| format!("资源清单解析失败: {e}"))
}

pub fn embedded_manifest() -> Result<Manifest, String> {
    parse_manifest(MANIFEST_JSON)
}

/// 流式计算文件 sha256（小写十六进制）。
pub fn file_sha256(path: &Path) -> Result<String, String> {
    let mut f = File::open(path).map_err(|e| format!("打开 {} 失败: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("读取 {} 失败: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// 引擎后端目录候选：显式指定 > 数据目录/backends（本程序下载安装的位置）> 资源目录/backends
/// > exe 旁 resources/backends > exe 旁 backends > 旧便携版。
#[must_use]
pub fn engine_root_candidates(paths: &DataPaths, explicit: Option<&Path>, exe_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(p) = explicit {
        out.push(p.to_path_buf());
    }
    let managed = paths.root.join("backends");
    if !out.contains(&managed) {
        out.push(managed);
    }
    if let Some(v) = std::env::var_os("HLZ_RESOURCES_DIR").filter(|v| !v.is_empty()) {
        out.push(PathBuf::from(v).join("backends"));
    }
    if let Some(dir) = exe_dir {
        out.push(dir.join("resources").join("backends"));
        out.push(dir.join("backends"));
    }
    if let Some(v) = std::env::var_os("HLZ_LEGACY_HOME").filter(|v| !v.is_empty()) {
        out.push(PathBuf::from(v).join("backends"));
    }
    let legacy = PathBuf::from(r"C:\RaperB-Typer\话痨熊\backends");
    if !out.contains(&legacy) {
        out.push(legacy);
    }
    out
}

/// 模型目录候选：显式指定 > DataPaths.models（默认即 `%LOCALAPPDATA%\Raper-B-Typer\models`）。
#[must_use]
pub fn model_root_candidates(paths: &DataPaths, explicit: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(p) = explicit {
        out.push(p.to_path_buf());
    }
    if !out.contains(&paths.models) {
        out.push(paths.models.clone());
    }
    out
}

fn first_existing_root<'a>(candidates: &'a [PathBuf], predicate: impl Fn(&Path) -> bool) -> Option<&'a Path> {
    candidates.iter().map(PathBuf::as_path).find(|root| predicate(root))
}

/// 检查全部引擎与模型资源。`hash` 为 true 时对存在的文件做完整 sha256。
#[must_use]
pub fn check_resources(
    manifest: &Manifest,
    paths: &DataPaths,
    exe_dir: Option<&Path>,
    engine_root: Option<&Path>,
    models_dir: Option<&Path>,
    hash: bool,
) -> Vec<AssetStatus> {
    let eng_roots = engine_root_candidates(paths, engine_root, exe_dir);
    let mod_roots = model_root_candidates(paths, models_dir);
    let mut statuses = Vec::with_capacity(manifest.engines.len() + manifest.models.len());

    // 显式指定的根目录只在该目录内核对，缺文件就报缺，不回退到旧安装里“凑数”。
    // 未显式指定时才按候选顺序找现存文件，找不到则报告首个候选位置。
    let explicit_engine = engine_root.map(|r| r.to_path_buf());
    let explicit_models = models_dir.map(|r| r.to_path_buf());
    for e in &manifest.engines {
        let eng_root = match (&explicit_engine, first_existing_root(&eng_roots, |r| r.join(&e.file).is_file())) {
            (Some(r), _) => Some(r.as_path()),
            (None, found) => found,
        }
        .or_else(|| eng_roots.first().map(PathBuf::as_path));
        let path = eng_root.map(|r| r.join(&e.file)).unwrap_or_else(|| PathBuf::from(&e.file));
        statuses.push(status_for("engine", &e.id, &e.label, &path, e.bytes, &e.sha256, hash));
    }
    for m in &manifest.models {
        let mod_root = match (&explicit_models, first_existing_root(&mod_roots, |r| r.join(&m.file).is_file())) {
            (Some(r), _) => Some(r.as_path()),
            (None, found) => found,
        }
        .or_else(|| mod_roots.first().map(PathBuf::as_path));
        let path = mod_root.map(|r| r.join(&m.file)).unwrap_or_else(|| PathBuf::from(&m.file));
        statuses.push(status_for("model", &m.id, &m.label, &path, m.bytes, &m.sha256, hash));
    }
    statuses
}

fn status_for(kind: &str, id: &str, label: &str, path: &Path, expected_bytes: u64, expected_sha: &str, hash: bool) -> AssetStatus {
    let present = path.is_file();
    let actual_bytes = if present { std::fs::metadata(path).ok().map(|m| m.len()) } else { None };
    let size_ok = actual_bytes == Some(expected_bytes);
    // 要求校验哈希时，读失败就是校验失败（Some(false)），不能当成“未校验所以放行”。
    let sha256_ok = if hash && present {
        Some(file_sha256(path).is_ok_and(|sum| sum.eq_ignore_ascii_case(expected_sha)))
    } else {
        None
    };
    let ok = present && size_ok && (!hash || sha256_ok == Some(true));
    AssetStatus {
        kind: kind.to_string(),
        id: id.to_string(),
        label: label.to_string(),
        path: path.display().to_string(),
        expected_bytes,
        present,
        actual_bytes,
        size_ok,
        sha256_ok,
        ok,
    }
}

/// 校验一个模型文件是否与清单一致（体积 + sha256）。
#[must_use]
pub fn verify_model(manifest: &Manifest, id: &str, file: &Path) -> Option<AssetStatus> {
    let m = manifest.models.iter().find(|m| m.id == id)?;
    Some(status_for("model", &m.id, &m.label, file, m.bytes, &m.sha256, true))
}

/// 按需下载模型：`curl.exe` 续传 → 校验体积与 sha256 → 原子改名到最终路径。
/// 返回最终路径；已存在且校验通过时直接返回（不重复下载）。
pub fn fetch_model(asset: &ModelAsset, dest_root: &Path) -> Result<PathBuf, String> {
    if !asset.url.starts_with("https://") {
        return Err(format!("拒绝非 https 的模型下载地址: {}", asset.url));
    }
    let dest = dest_root.join(&asset.file);
    // 校验通过才采用已有文件；校验不通过也保留原文件不动，下载到旁边，验过再原子替换。
    if dest.is_file() {
        let st = status_for("model", &asset.id, &asset.label, &dest, asset.bytes, &asset.sha256, true);
        if st.ok {
            return Ok(dest);
        }
        return Err(format!("已有模型文件未通过校验，未改动它（如需重新下载请先自行移走）: {}", dest.display()));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建模型目录失败: {e}"))?;
    }
    let part = dest.with_extension(format!(
        "{}.part",
        dest.extension().and_then(|e| e.to_str()).unwrap_or("bin")
    ));
    // 只允许续传 .part；若 .part 已经等于目标体积但仍校验不过，说明是坏件，删除后从头下。
    if let Ok(meta) = std::fs::metadata(&part) {
        if meta.len() == asset.bytes {
            let ok = file_sha256(&part).map(|sum| sum.eq_ignore_ascii_case(&asset.sha256)).unwrap_or(false);
            if !ok {
                let _ = std::fs::remove_file(&part);
            }
        } else if meta.len() > asset.bytes {
            let _ = std::fs::remove_file(&part);
        }
    }
    let status = Command::new("curl.exe")
        .args(["-L", "-C", "-", "--retry", "3", "--retry-delay", "2", "--connect-timeout", "20", "-sS", "-o"])
        .arg(&part)
        .arg(&asset.url)
        .status()
        .map_err(|e| format!("无法启动 curl.exe（Windows 10+ 自带）: {e}"))?;
    if !status.success() {
        return Err(format!("下载失败 curl 退出码 {:?}（已保留 .part 可续传）: {}", status.code(), part.display()));
    }
    let size = std::fs::metadata(&part).map_err(|e| format!("读取下载文件失败: {e}"))?.len();
    if size != asset.bytes {
        return Err(format!("下载体积不符: 期望 {} 实际 {size}，保留 {}", asset.bytes, part.display()));
    }
    let sum = file_sha256(&part)?;
    if !sum.eq_ignore_ascii_case(&asset.sha256) {
        let _ = std::fs::remove_file(&part);
        return Err(format!("sha256 不符: 期望 {} 实际 {sum}（已删除损坏的下载文件）", asset.sha256));
    }
    std::fs::rename(&part, &dest).map_err(|e| format!("改名到最终位置失败: {e}"))?;
    Ok(dest)
}

// ───────────────────────── 引擎下载与安装（zip → backends/<bin-*>/）─────────────────────────

/// 引擎下载进度：`bytes` 是本次要下的全部压缩包体积（CUDA 含 cudart 包）。
#[derive(Debug, Clone, Serialize)]
pub struct EngineDownload {
    pub id: String,
    pub downloaded: u64,
    pub bytes: u64,
    pub done: bool,
    pub path: String,
}

fn archive_name(url: &str) -> &str {
    url.rsplit('/').next().filter(|s| !s.is_empty()).unwrap_or("archive.zip")
}

fn engine_staging_dir(engine_root: &Path, id: &str) -> PathBuf {
    engine_root.join(".staging").join(id)
}

fn engine_part_path(engine_root: &Path, asset: &EngineAsset, url: &str) -> Option<PathBuf> {
    if url.is_empty() {
        return None;
    }
    Some(engine_staging_dir(engine_root, &asset.id).join(format!("{}.part", archive_name(url))))
}

/// 读某个引擎当前的落盘进度：已就绪的最终 exe，或正在下载的 zip `.part`。
#[must_use]
pub fn engine_progress(asset: &EngineAsset, engine_root: &Path) -> EngineDownload {
    let final_exe = engine_root.join(&asset.file);
    let total = asset.archive_bytes.saturating_add(asset.cudart_bytes);
    let done = std::fs::metadata(&final_exe).map(|m| m.is_file() && m.len() == asset.bytes).unwrap_or(false);
    let mut downloaded = if done { total } else { 0 };
    if !done {
        for (url, bytes) in [(&asset.url, asset.archive_bytes), (&asset.cudart_url, asset.cudart_bytes)] {
            if let Some(part) = engine_part_path(engine_root, asset, url) {
                if let Ok(meta) = std::fs::metadata(&part) {
                    downloaded = downloaded.saturating_add(meta.len().min(bytes));
                }
            }
        }
    }
    EngineDownload { id: asset.id.clone(), downloaded, bytes: total, done, path: final_exe.display().to_string() }
}

/// 下载一个 https 资源到 `part`，支持 `.part` 续传；完整且 sha256 一致才算成功。
fn download_verified(url: &str, part: &Path, bytes: u64, sha: &str, what: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err(format!("拒绝非 https 的{what}下载地址: {url}"));
    }
    if bytes == 0 || sha.len() != 64 {
        return Err(format!("资源清单缺少{what}的体积或 sha256"));
    }
    if let Ok(meta) = std::fs::metadata(part) {
        let len = meta.len();
        if len == bytes {
            if file_sha256(part).is_ok_and(|sum| sum.eq_ignore_ascii_case(sha)) {
                return Ok(());
            }
            // 体积凑够但哈希不对：是坏件，删掉重下，不让续传卡死。
            let _ = std::fs::remove_file(part);
        } else if len > bytes {
            let _ = std::fs::remove_file(part);
        }
    }
    if let Some(parent) = part.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建下载目录失败: {e}"))?;
    }
    let status = Command::new("curl.exe")
        .args(["-L", "-C", "-", "--retry", "3", "--retry-delay", "2", "--connect-timeout", "20", "-sS", "-o"])
        .arg(part)
        .arg(url)
        .status()
        .map_err(|e| format!("无法启动 curl.exe（Windows 10+ 自带）: {e}"))?;
    if !status.success() {
        return Err(format!(
            "{what}下载失败（curl 退出码 {:?}），已保留未完成的文件可续传: {}",
            status.code(),
            part.display()
        ));
    }
    let size = std::fs::metadata(part).map_err(|e| format!("读取{what}下载文件失败: {e}"))?.len();
    if size != bytes {
        return Err(format!("{what}下载体积不符：期望 {bytes} 实际 {size}，保留 {}", part.display()));
    }
    let sum = file_sha256(part)?;
    if !sum.eq_ignore_ascii_case(sha) {
        let _ = std::fs::remove_file(part);
        return Err(format!("{what} sha256 不符：期望 {sha} 实际 {sum}（已删除损坏的下载文件，可重新点击下载）"));
    }
    Ok(())
}

fn le16(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

fn le32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

/// 把 ZIP 条目名变成安全的相对路径：拒绝绝对路径、`..`、盘符，目录条目返回 None。
fn zip_safe_path(raw: &str) -> Result<Option<PathBuf>, String> {
    let is_dir = raw.ends_with('/') || raw.ends_with('\\');
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') {
        return Err(format!("ZIP 内含绝对路径条目: {raw}"));
    }
    let mut out = PathBuf::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains(':') {
            return Err(format!("ZIP 内含不安全的路径条目: {raw}"));
        }
        out.push(part);
    }
    if is_dir || out.as_os_str().is_empty() {
        return Ok(None);
    }
    Ok(Some(out))
}

/// 解压一个普通 ZIP（仅 store/deflate，不支持 ZIP64 / 加密 / 符号链接）到 `dest`。
/// 逐条目流式解压并校验 CRC32 与解压后体积；返回解出的文件数。
pub fn extract_zip(zip: &Path, dest: &Path) -> Result<usize, String> {
    let mut file = File::open(zip).map_err(|e| format!("打开压缩包 {} 失败: {e}", zip.display()))?;
    let file_len = file.metadata().map_err(|e| e.to_string())?.len();
    if file_len < 22 {
        return Err(format!("{} 不是有效的 ZIP（文件过小）", zip.display()));
    }
    let tail_len = file_len.min(65_557) as usize;
    let mut tail = vec![0u8; tail_len];
    file.seek(SeekFrom::Start(file_len - tail_len as u64)).map_err(|e| e.to_string())?;
    file.read_exact(&mut tail).map_err(|e| e.to_string())?;
    let mut eocd = None;
    let mut idx = tail_len - 22;
    loop {
        if tail[idx..idx + 4] == [0x50, 0x4b, 0x05, 0x06] {
            let comment_len = le16(&tail, idx + 20) as usize;
            if idx + 22 + comment_len == tail_len {
                eocd = Some(idx);
                break;
            }
        }
        if idx == 0 {
            break;
        }
        idx -= 1;
    }
    let p = eocd.ok_or_else(|| format!("{} 不是有效的 ZIP（找不到目录尾）", zip.display()))?;
    let entries = le16(&tail, p + 10) as usize;
    let cd_size = le32(&tail, p + 12) as u64;
    let cd_off = le32(&tail, p + 16) as u64;
    if entries == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_off == 0xFFFF_FFFF {
        return Err("暂不支持 ZIP64 压缩包".to_string());
    }
    if cd_off.checked_add(cd_size).map_or(true, |end| end > file_len) {
        return Err(format!("{} 的 ZIP 目录越界", zip.display()));
    }
    let mut cd = vec![0u8; cd_size as usize];
    file.seek(SeekFrom::Start(cd_off)).map_err(|e| e.to_string())?;
    file.read_exact(&mut cd).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dest).map_err(|e| format!("创建解压目录失败: {e}"))?;
    let mut pos = 0usize;
    let mut files = 0usize;
    let mut buf = vec![0u8; 64 * 1024];
    for _ in 0..entries {
        if pos + 46 > cd.len() || cd[pos..pos + 4] != [0x50, 0x4b, 0x01, 0x02] {
            return Err(format!("{} 的 ZIP 目录条目损坏", zip.display()));
        }
        let flags = le16(&cd, pos + 8);
        let method = le16(&cd, pos + 10);
        let expected_crc = le32(&cd, pos + 16);
        let comp_size = le32(&cd, pos + 20) as u64;
        let uncomp_size = le32(&cd, pos + 24) as u64;
        let name_len = le16(&cd, pos + 28) as usize;
        let extra_len = le16(&cd, pos + 30) as usize;
        let comment_len = le16(&cd, pos + 32) as usize;
        let ext_attr = le32(&cd, pos + 38);
        let local_off = le32(&cd, pos + 42) as u64;
        let name_end = pos + 46 + name_len;
        if name_end + extra_len + comment_len > cd.len() {
            return Err(format!("{} 的 ZIP 目录条目越界", zip.display()));
        }
        let raw_name = String::from_utf8_lossy(&cd[pos + 46..name_end]).into_owned();
        pos = name_end + extra_len + comment_len;
        if flags & 0x1 != 0 {
            return Err(format!("ZIP 内含加密条目，无法解压: {raw_name}"));
        }
        let Some(rel) = zip_safe_path(&raw_name)? else {
            // 目录条目：只建空目录，不写内容。
            let norm = raw_name.replace('\\', "/");
            let mut dir = PathBuf::new();
            for part in norm.split('/') {
                if !part.is_empty() && part != "." {
                    dir.push(part);
                }
            }
            std::fs::create_dir_all(dest.join(dir)).map_err(|e| format!("创建子目录失败: {e}"))?;
            continue;
        };
        if (ext_attr >> 16) & 0o170000 == 0o120000 {
            return Err(format!("ZIP 内含符号链接条目: {raw_name}"));
        }
        if method != 0 && method != 8 {
            return Err(format!("ZIP 条目使用了不支持的压缩方式 {method}: {raw_name}"));
        }
        let mut local = [0u8; 30];
        file.seek(SeekFrom::Start(local_off)).map_err(|e| e.to_string())?;
        file.read_exact(&mut local).map_err(|e| format!("读取本地文件头失败: {e}"))?;
        if local[..4] != [0x50, 0x4b, 0x03, 0x04] {
            return Err(format!("ZIP 本地文件头损坏: {raw_name}"));
        }
        let data_off = local_off + 30 + le16(&local, 26) as u64 + le16(&local, 28) as u64;
        if data_off.checked_add(comp_size).map_or(true, |end| end > file_len) {
            return Err(format!("ZIP 条目数据越界: {raw_name}"));
        }
        let out_path = dest.join(&rel);
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建子目录失败: {e}"))?;
        }
        file.seek(SeekFrom::Start(data_off)).map_err(|e| e.to_string())?;
        let mut limited = (&mut file).take(comp_size);
        let mut out = File::create(&out_path).map_err(|e| format!("创建 {} 失败: {e}", out_path.display()))?;
        let mut crc = Crc::new();
        let mut written: u64 = 0;
        let copy_result: Result<(), String> = (|| {
            if method == 0 {
                loop {
                    let n = limited.read(&mut buf).map_err(|e| format!("读取压缩包失败: {e}"))?;
                    if n == 0 {
                        break;
                    }
                    crc.update(&buf[..n]);
                    out.write_all(&buf[..n]).map_err(|e| format!("写入 {} 失败: {e}", out_path.display()))?;
                    written += n as u64;
                }
            } else {
                let mut decoder = DeflateDecoder::new(&mut limited);
                loop {
                    let n = decoder.read(&mut buf).map_err(|e| format!("解压 {raw_name} 失败: {e}"))?;
                    if n == 0 {
                        break;
                    }
                    crc.update(&buf[..n]);
                    out.write_all(&buf[..n]).map_err(|e| format!("写入 {} 失败: {e}", out_path.display()))?;
                    written += n as u64;
                }
            }
            Ok(())
        })();
        drop(out);
        if let Err(e) = copy_result {
            let _ = std::fs::remove_file(&out_path);
            return Err(e);
        }
        if written != uncomp_size || crc.sum() != expected_crc {
            let _ = std::fs::remove_file(&out_path);
            return Err(format!("ZIP 条目校验失败（大小或 CRC 不符）: {raw_name}"));
        }
        files += 1;
    }
    Ok(files)
}

/// 下载并安装一个引擎到 `engine_root`：解压到 `.staging/<id>/extract`，校验 exe 体积与 sha256 后，
/// 再把解压目录整体改名为 `engine_root/<exe 所在目录>`。成功后清理暂存；失败保留已下完的 zip 可续传。
pub fn fetch_engine(asset: &EngineAsset, engine_root: &Path) -> Result<PathBuf, String> {
    if !asset.url.starts_with("https://") {
        return Err(format!("拒绝非 https 的引擎下载地址: {}", asset.url));
    }
    let final_exe = engine_root.join(&asset.file);
    if let Ok(meta) = std::fs::metadata(&final_exe) {
        if meta.is_file() && meta.len() == asset.bytes {
            if file_sha256(&final_exe).is_ok_and(|s| s.eq_ignore_ascii_case(&asset.sha256)) {
                return Ok(final_exe);
            }
        }
    }
    let staging = engine_staging_dir(engine_root, &asset.id);
    std::fs::create_dir_all(&staging).map_err(|e| format!("创建引擎暂存目录失败: {e}"))?;
    let main_part = engine_part_path(engine_root, asset, &asset.url).ok_or_else(|| "引擎清单缺少下载地址".to_string())?;
    download_verified(&asset.url, &main_part, asset.archive_bytes, &asset.archive_sha256, "引擎包")?;
    let extract = staging.join("extract");
    if extract.exists() {
        std::fs::remove_dir_all(&extract).map_err(|e| format!("清理上次解压目录失败: {e}"))?;
    }
    extract_zip(&main_part, &extract)?;
    if !asset.cudart_url.is_empty() {
        let cudart_part = engine_part_path(engine_root, asset, &asset.cudart_url).ok_or_else(|| "CUDA 清单缺少运行库地址".to_string())?;
        download_verified(&asset.cudart_url, &cudart_part, asset.cudart_bytes, &asset.cudart_sha256, "CUDA 运行库")?;
        extract_zip(&cudart_part, &extract)?;
    }
    let exe_name = Path::new(&asset.file).file_name().ok_or_else(|| format!("清单里的引擎路径无效: {}", asset.file))?;
    let staged_exe = extract.join(exe_name);
    let staged_len = std::fs::metadata(&staged_exe).map_err(|e| format!("解压后缺少 {}: {e}", staged_exe.display()))?.len();
    if staged_len != asset.bytes {
        return Err(format!("解压后的引擎体积不符：期望 {} 实际 {staged_len}", asset.bytes));
    }
    let staged_sha = file_sha256(&staged_exe)?;
    if !staged_sha.eq_ignore_ascii_case(&asset.sha256) {
        return Err(format!("解压后的引擎 sha256 不符：期望 {} 实际 {staged_sha}", asset.sha256));
    }
    let dest_dir = final_exe.parent().ok_or_else(|| format!("清单里的引擎路径无效: {}", asset.file))?;
    std::fs::create_dir_all(engine_root).map_err(|e| format!("创建引擎根目录失败: {e}"))?;
    let backup = staging.join(format!("old-{}", std::process::id()));
    let had_old = dest_dir.exists();
    if had_old {
        if backup.exists() {
            let _ = std::fs::remove_dir_all(&backup);
        }
        std::fs::rename(dest_dir, &backup).map_err(|e| format!("无法移开旧引擎目录 {}: {e}", dest_dir.display()))?;
    }
    if let Err(e) = std::fs::rename(&extract, dest_dir) {
        if had_old {
            let _ = std::fs::rename(&backup, dest_dir);
        }
        return Err(format!("安装引擎到 {} 失败: {e}", dest_dir.display()));
    }
    let _ = std::fs::remove_dir_all(&staging);
    Ok(final_exe)
}

/// 写一个文件（测试/诊断辅助）。
pub fn write_text(path: &Path, text: &str) -> Result<(), String> {
    let mut f = File::create(path).map_err(|e| e.to_string())?;
    f.write_all(text.as_bytes()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试只写任务自己的 tmp，不碰系统盘临时目录。
    fn test_root(name: &str) -> PathBuf {
        let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        // legacy layout: <task>/src/crates/hlz-core -> <task>/tmp ; fresh checkout: <repo>/crates/hlz-core -> <repo>/tmp
        let task_root = match crate_dir.parent().and_then(|p| p.parent()).and_then(|p| p.file_name()) {
            Some(name) if name == "src" => crate_dir.join("../../.."),
            _ => crate_dir.join("../.."),
        };
        let dir = task_root.join("tmp/cargo-test").join(format!("resources-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn embedded_manifest_is_valid_and_has_expected_entries() {
        let m = embedded_manifest().expect("embedded manifest must parse");
        assert_eq!(m.version, 2);
        assert_eq!(m.engines.len(), 4, "显卡枚举 + CPU 兜底共四种引擎构建");
        for id in ["vulkan-server", "cpu-server", "cuda12.4-server", "cuda13.3-server"] {
            assert!(m.engines.iter().any(|e| e.id == id), "缺少引擎条目 {id}");
        }
        for e in &m.engines {
            assert!(e.bytes > 0 && e.archive_bytes > 0, "{} 体积缺失", e.id);
            assert_eq!(e.sha256.len(), 64, "{} exe sha 长度", e.id);
            assert_eq!(e.archive_sha256.len(), 64, "{} 压缩包 sha 长度", e.id);
            assert!(e.url.starts_with("https://"), "{} 下载地址必须是 https", e.id);
            assert!(e.file.starts_with("bin"), "{} 应解到 backends/bin*/ 下", e.id);
            if e.id.starts_with("cuda") {
                assert!(e.cudart_url.starts_with("https://"), "{} 需要 cudart", e.id);
                assert!(e.cudart_bytes > 0 && e.cudart_sha256.len() == 64);
            }
        }
        assert_eq!(m.models.len(), 2);
        for md in &m.models {
            assert_eq!(md.sha256.len(), 64);
            assert!(md.url.starts_with("https://"));
        }
    }

    #[test]
    fn embedded_model_downloads_are_pinned_and_keep_verified_artifacts() {
        let m = embedded_manifest().unwrap();
        let expected = [
            (
                "r2t2-q4_k_m",
                "r2t2-q4_k_m/r2t2-q4_k_m.gguf",
                1_186_939_968,
                "d740d6636f2ea2f3736800c3c88a6e22ecb6c0f26c567fe22b0572ae9c2c4ec8",
                "https://hf-mirror.com/Nairod785/Confucius4-R2T2-1.7B-GGUF/resolve/b1ea19256fb77a8d8ab7b091dc75378e15952605/r2t2-q4_k_m.gguf",
            ),
            (
                "r2t2-q8_0",
                "r2t2-q8_0/r2t2-q8_0.gguf",
                2_477_512_064,
                "19f5ccd624484bcb5d44301437de41560b0ecc40c430e8850dfeefefbe82ccf5",
                "https://hf-mirror.com/davidxifeng/Confucius4-R2T2-gguf/resolve/a8e6b385d7df7eae9519363e07034a209004797a/r2t2-q8_0.gguf",
            ),
        ];
        for (id, file, bytes, sha256, url) in expected {
            let model = m.models.iter().find(|model| model.id == id).unwrap();
            // Pin the downloadable revision without changing the model identity,
            // installed relative path, or the size/hash checked after download.
            assert_eq!((model.file.as_str(), model.bytes, model.sha256.as_str()), (file, bytes, sha256));
            assert_eq!(model.url, url);
            let revision = model.url.split("/resolve/").nth(1).unwrap().split('/').next().unwrap();
            assert_eq!(revision.len(), 40);
            assert!(revision.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
        }
    }

    #[test]
    fn status_reports_missing_mismatch_and_ok() {
        let dir = test_root("test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.bin");
        std::fs::write(&f, b"hello world").unwrap();
        let sum = file_sha256(&f).unwrap();
        let ok = status_for("model", "a", "A", &f, 11, &sum, true);
        assert!(ok.ok);
        assert_eq!(ok.sha256_ok, Some(true));
        let bad_size = status_for("model", "a", "A", &f, 12, &sum, false);
        assert!(!bad_size.ok && !bad_size.size_ok && bad_size.sha256_ok.is_none());
        let bad_hash = status_for("model", "a", "A", &f, 11, &"0".repeat(64), true);
        assert!(!bad_hash.ok && bad_hash.size_ok && bad_hash.sha256_ok == Some(false));
        let missing = status_for("model", "a", "A", &dir.join("none.bin"), 11, &sum, true);
        assert!(!missing.ok && !missing.present && missing.actual_bytes.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn check_resolves_overridden_roots() {
        let dir = test_root("roots");
        let eng = dir.join("eng");
        let models = dir.join("models");
        std::fs::create_dir_all(eng.join("bin-vulkan")).unwrap();
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(eng.join("bin-vulkan").join("audiocpp_server.exe"), b"x").unwrap();
        let manifest = embedded_manifest().unwrap();
        let paths = DataPaths::from_root(dir.join("data"), hlz_storage::DataMode::LocalAppData);
        let st = check_resources(&manifest, &paths, None, Some(&eng), Some(&models), false);
        let vulkan = st.iter().find(|s| s.id == "vulkan-server").unwrap();
        assert!(vulkan.present);
        assert!(!vulkan.size_ok); // 字节对不上清单
        let model = st.iter().find(|s| s.id == "r2t2-q4_k_m").unwrap();
        assert!(!model.present);
        assert!(model.path.starts_with(models.display().to_string().as_str()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn explicit_root_does_not_fall_back_to_other_locations() {
        let dir = test_root("explicit");
        let eng = dir.join("empty-eng");
        let models = dir.join("empty-models");
        std::fs::create_dir_all(&eng).unwrap();
        std::fs::create_dir_all(&models).unwrap();
        let manifest = embedded_manifest().unwrap();
        let paths = DataPaths::from_root(dir.join("data"), hlz_storage::DataMode::LocalAppData);
        let st = check_resources(&manifest, &paths, None, Some(&eng), Some(&models), false);
        for s in &st {
            assert!(!s.present, "显式根缺文件不得回退到旧安装: {}", s.summary());
            assert!(s.path.starts_with(if s.kind == "engine" { eng.display().to_string() } else { models.display().to_string() }.as_str()));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verify_model_treats_hash_read_failure_as_not_ok() {
        // 一个目录伪装成模型文件：体积不符且不可读为文件，绝不能报 ok。
        let dir = test_root("unreadable");
        let fake = dir.join("fake-model");
        std::fs::create_dir_all(&fake).unwrap();
        let manifest = embedded_manifest().unwrap();
        let st = verify_model(&manifest, "r2t2-q4_k_m", &fake);
        // 目录不是文件 → present=false → ok=false；即使构造 present 状态，读失败也必须 ok=false。
        assert!(st.map(|s| !s.ok).unwrap_or(true));
        let status = status_for("model", "x", "X", &fake, 0, &"0".repeat(64), true);
        assert!(!status.ok, "哈希读取失败不能被当作通过");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fetch_model_rejects_non_https_and_keeps_invalid_existing_file() {
        let dir = test_root("fetch");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bad_url = ModelAsset {
            id: "x".into(), label: "X".into(), file: "x/y.gguf".into(), bytes: 4,
            sha256: "0".repeat(64), url: "http://example.invalid/y.gguf".into(),
        };
        assert!(fetch_model(&bad_url, &dir).unwrap_err().contains("https"));
        let dest = dir.join("x/y.gguf");
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::write(&dest, b"keep me").unwrap();
        let asset = ModelAsset { url: "https://example.invalid/y.gguf".into(), bytes: 4, ..bad_url };
        let err = fetch_model(&asset, &dir).unwrap_err();
        assert!(err.contains("未改动它"), "err={err}");
        assert_eq!(std::fs::read(&dest).unwrap(), b"keep me", "已有文件在校验失败时不得被删除或覆盖");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn managed_backends_come_before_bundled_roots() {
        let dir = test_root("roots-order");
        let paths = DataPaths::from_root(dir.join("data"), hlz_storage::DataMode::LocalAppData);
        let exe_dir = dir.join("app");
        let cands = engine_root_candidates(&paths, None, Some(&exe_dir));
        let managed = paths.root.join("backends");
        let pos = |p: &Path| cands.iter().position(|c| c == p).unwrap_or(usize::MAX);
        assert_eq!(pos(&managed), 0, "下载安装目录应是第一优先（显式根未指定时）: {cands:?}");
        assert!(pos(&exe_dir.join("backends")) > 0);
        let explicit = dir.join("custom");
        let cands = engine_root_candidates(&paths, Some(&explicit), Some(&exe_dir));
        assert_eq!(cands[0], explicit, "显式根继续优先");
        assert_eq!(cands[1], managed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn sha_hex(data: &[u8]) -> String {
        format!("{:x}", Sha256::digest(data))
    }

    fn deflate_raw(data: &[u8]) -> Vec<u8> {
        let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(data).unwrap();
        enc.finish().unwrap()
    }

    /// 手写一个普通 ZIP（store/deflate，无数据描述符），用于验证解压器本身。
    fn build_zip(entries: &[(&str, Vec<u8>, u16)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data, method) in entries {
            let comp = if *method == 8 { deflate_raw(data) } else { data.clone() };
            let mut crc = Crc::new();
            crc.update(data);
            let crc = crc.sum();
            let offset = out.len() as u32;
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&comp);
            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&method.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let cd_off = out.len() as u32;
        let cd_size = central.len() as u32;
        let count = entries.len() as u16;
        out.extend_from_slice(&central);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn zip_extract_handles_deflate_store_and_rejects_traversal() {
        let dir = test_root("zip-roundtrip");
        let zip_path = dir.join("sample.zip");
        let payload = vec![b'Z'; 200_000];
        let bytes = build_zip(&[
            ("audiocpp_server.exe", payload.clone(), 8),
            ("ggml.dll", b"stored-dll".to_vec(), 0),
            ("models/", vec![], 0),
            ("models/keep.txt", b"nested".to_vec(), 8),
        ]);
        std::fs::write(&zip_path, &bytes).unwrap();
        let out = dir.join("out");
        let count = extract_zip(&zip_path, &out).unwrap();
        assert_eq!(count, 3);
        assert_eq!(std::fs::read(out.join("audiocpp_server.exe")).unwrap(), payload);
        assert_eq!(std::fs::read(out.join("ggml.dll")).unwrap(), b"stored-dll");
        assert_eq!(std::fs::read(out.join("models/keep.txt")).unwrap(), b"nested");
        assert!(out.join("models").is_dir());

        let evil = dir.join("evil.zip");
        std::fs::write(&evil, build_zip(&[("../escape.txt", b"x".to_vec(), 0)])).unwrap();
        let err = extract_zip(&evil, &dir.join("evil-out")).unwrap_err();
        assert!(err.contains("不安全"), "err={err}");
        assert!(!dir.join("escape.txt").exists());
        assert!(zip_safe_path("C:/Windows/x.dll").is_err());
        assert!(zip_safe_path("/abs/x").is_err());
        assert!(zip_safe_path("a/./b.dll").unwrap().is_some());
        assert!(zip_safe_path("dir/").unwrap().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fetch_engine_installs_main_and_cudart_from_verified_zips_offline() {
        // 预先放好「已经下完并通过 sha 校验」的 .part，无需联网即可验证解压→校验 exe→改名安装整条链。
        let dir = test_root("engine-install");
        let root = dir.join("backends");
        let exe_payload = b"fake-engine-exe-payload".to_vec();
        let main_zip = build_zip(&[
            ("audiocpp_server.exe", exe_payload.clone(), 8),
            ("ggml.dll", b"dll-bytes".to_vec(), 0),
        ]);
        let cudart_zip = build_zip(&[("cudart64_12.dll", b"cudart-bytes".to_vec(), 0)]);
        let asset = EngineAsset {
            id: "fake-cuda-server".into(),
            label: "Fake CUDA".into(),
            file: "bin-fake-cuda12.4/audiocpp_server.exe".into(),
            bytes: exe_payload.len() as u64,
            sha256: sha_hex(&exe_payload),
            url: "https://example.invalid/main.zip".into(),
            archive_bytes: main_zip.len() as u64,
            archive_sha256: sha_hex(&main_zip),
            cudart_url: "https://example.invalid/cudart.zip".into(),
            cudart_bytes: cudart_zip.len() as u64,
            cudart_sha256: sha_hex(&cudart_zip),
        };
        let staging = root.join(".staging").join(&asset.id);
        std::fs::create_dir_all(&staging).unwrap();
        // 先只放一半主包，进度应只算已下的字节。
        std::fs::write(staging.join("main.zip.part"), &main_zip[..main_zip.len() / 2]).unwrap();
        let partial = engine_progress(&asset, &root);
        assert!(!partial.done);
        assert_eq!(partial.downloaded, (main_zip.len() / 2) as u64);
        assert_eq!(partial.bytes, (main_zip.len() + cudart_zip.len()) as u64);
        // 再补齐两个完整包。
        std::fs::write(staging.join("main.zip.part"), &main_zip).unwrap();
        std::fs::write(staging.join("cudart.zip.part"), &cudart_zip).unwrap();
        let ready = engine_progress(&asset, &root);
        assert!(!ready.done);
        assert_eq!(ready.downloaded, ready.bytes);

        let out = fetch_engine(&asset, &root).unwrap();
        assert_eq!(out, root.join("bin-fake-cuda12.4/audiocpp_server.exe"));
        assert_eq!(std::fs::read(&out).unwrap(), exe_payload);
        assert_eq!(std::fs::read(root.join("bin-fake-cuda12.4/ggml.dll")).unwrap(), b"dll-bytes");
        assert_eq!(std::fs::read(root.join("bin-fake-cuda12.4/cudart64_12.dll")).unwrap(), b"cudart-bytes");
        assert!(!staging.exists(), "安装成功后暂存目录应清理");
        let done = engine_progress(&asset, &root);
        assert!(done.done);
        assert_eq!(done.downloaded, done.bytes);
        // 再次调用直接返回已安装的 exe，不重建目录。
        assert_eq!(fetch_engine(&asset, &root).unwrap(), out);

        // 校验不过的 exe 不得安装。
        let bad = EngineAsset { id: "bad-server".into(), file: "bin-bad/audiocpp_server.exe".into(), sha256: "0".repeat(64), ..asset.clone() };
        let bad_staging = root.join(".staging").join(&bad.id);
        std::fs::create_dir_all(&bad_staging).unwrap();
        std::fs::write(bad_staging.join("main.zip.part"), &main_zip).unwrap();
        std::fs::write(bad_staging.join("cudart.zip.part"), &cudart_zip).unwrap();
        let err = fetch_engine(&bad, &root).unwrap_err();
        assert!(err.contains("sha256 不符"), "err={err}");
        assert!(!root.join("bin-bad/audiocpp_server.exe").exists());

        // 非 https 地址直接拒绝。
        let http = EngineAsset { url: "http://example.invalid/main.zip".into(), ..asset.clone() };
        assert!(fetch_engine(&http, &root).unwrap_err().contains("https"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
