//! 纯文本后处理：尾静音裁剪、重复折叠、热词替换、Unicode 注入分块。
//! 不依赖任何平台 API，方便单元测试与旧版行为对照。

/// 默认静音判定阈值（16-bit PCM RMS）。
pub const RMS_SILENCE: f64 = 260.0;
/// 默认尾静音时长上限（秒）。
pub const TAIL_SILENCE_S: f64 = 0.3;
/// 录音封顶（秒）。
pub const MAX_RECORD_S: f64 = 110.0;
/// 16 kHz / s16le / mono 每秒字节数。
pub const BYTES_PER_SEC: usize = 16_000 * 2;

/// 计算一小段 s16le 单声道 PCM 的 RMS。奇数字节丢弃末尾半样本。
#[must_use]
pub fn rms_s16le(pcm: &[u8]) -> f64 {
    let samples: Vec<f64> = pcm
        .chunks_exact(2)
        .map(|c| f64::from(i16::from_le_bytes([c[0], c[1]])))
        .collect();
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f64>() / samples.len() as f64).sqrt()
}

/// 自动增益参数，与旧版 `dictate.py` 的 AGC_* 常量一致。
pub const AGC_RMS_MIN: f64 = 520.0;
pub const AGC_RMS_TARGET: f64 = 1300.0;
pub const AGC_GAIN_MAX: f64 = 12.0;

/// 录音后自动增益：音量偏小时线性放大到目标 RMS，最多放 12 倍。
/// 输入 s16le 单声道；音量已够（RMS >= 520）或静音到无样本时原样返回。
#[must_use]
pub fn auto_gain_s16le(pcm: &[u8]) -> Vec<u8> {
    let rms = rms_s16le(pcm);
    if rms <= 0.0 || rms >= AGC_RMS_MIN {
        return pcm.to_vec();
    }
    let gain = (AGC_RMS_TARGET / rms.max(1.0)).min(AGC_GAIN_MAX);
    let mut out = Vec::with_capacity(pcm.len());
    for c in pcm.chunks_exact(2) {
        let s = f64::from(i16::from_le_bytes([c[0], c[1]])) * gain;
        let v = s.round().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    if pcm.len() % 2 == 1 {
        out.push(pcm[pcm.len() - 1]);
    }
    out
}

/// 裁剪尾部连续低于阈值的静音，最多保留 `max_tail_s` 秒。
/// 前导静音保留（它通常只是录音设备启动延迟的余量）。
#[must_use]
pub fn trim_tail_silence(pcm: &[u8], rms_threshold: f64, max_tail_s: f64) -> &[u8] {
    if pcm.is_empty() {
        return pcm;
    }
    // 以 20 ms 为一窗从尾部向前找最后一个有声窗。
    let window_bytes = BYTES_PER_SEC / 50 * 2; // 20ms * 2 bytes/sample
    let usable_len = pcm.len() - (pcm.len() % 2);
    let data = &pcm[..usable_len];
    let mut last_voice_end = 0usize;
    let mut start = 0usize;
    while start < data.len() {
        let end = (start + window_bytes).min(data.len());
        if rms_s16le(&data[start..end]) >= rms_threshold {
            last_voice_end = end;
        }
        start = end;
    }
    if last_voice_end == 0 {
        return &data[..0];
    }
    let max_tail_bytes = (max_tail_s * BYTES_PER_SEC as f64) as usize;
    let max_tail_bytes = max_tail_bytes - (max_tail_bytes % 2);
    let end = (last_voice_end + max_tail_bytes).min(data.len());
    &data[..end]
}

/// 对齐旧版 `dedup_double`（dictate.py:959-980）：先去掉首尾空白，并把句尾的
/// 标点/空格暂存为 `tail`；剩下的 `body` 若被逗号/顿号切成两段完全相同且每段
/// ≥2 字，或去掉 ASCII 空格后前后两半相同且整串 ≥8 字，就折叠为前半并拼回
/// `tail`；其余返回去掉首尾空白后的原文。
#[must_use]
pub fn dedup_double(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() < 6 {
        return trimmed.to_string();
    }
    const TAIL_PUNCT: &str = "。！？!?，,.、；;：: ";
    let mut body = trimmed;
    let mut tail = String::new();
    while let Some(last) = body.chars().next_back() {
        if !TAIL_PUNCT.contains(last) {
            break;
        }
        tail.insert(0, last);
        body = &body[..body.len() - last.len_utf8()];
    }
    let parts: Vec<&str> = body
        .split([',', '，', '、'])
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() == 2
        && parts[0] == parts[1]
        && parts[0].chars().count() >= 2
    {
        return format!("{}{}", parts[0], tail);
    }
    // 旧版只去掉 ASCII 空格，不删句中标点。
    let flat: String = body.chars().filter(|&c| c != ' ').collect();
    let count = flat.chars().count();
    if count >= 8 && count % 2 == 0 {
        let half = count / 2;
        let first: String = flat.chars().take(half).collect();
        let second: String = flat.chars().skip(half).collect();
        if first == second {
            return format!("{first}{tail}");
        }
    }
    trimmed.to_string()
}

fn cjk_digit_value(ch: char) -> Option<char> {
    Some(match ch {
        '零' | '〇' => '0',
        '一' => '1',
        '二' => '2',
        '三' => '3',
        '四' => '4',
        '五' => '5',
        '六' => '6',
        '七' => '7',
        '八' => '8',
        '九' => '9',
        _ => return None,
    })
}

fn is_dict_span_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric()
        || matches!(ch, '-' | '_' | '.')
        || cjk_digit_value(ch).is_some()
}

/// 旧版 `_dict_norm`：中文数字归一为阿拉伯数字、Unicode 字母数字转小写，
/// 其它字符（空格、点、连字符等）直接丢弃。返回 String 而不是字节，保持
/// 对非 ASCII 字母数字的旧版 Unicode `isalnum`/`lower` 行为。
fn dict_norm(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if let Some(digit) = cjk_digit_value(ch) {
            out.push(digit);
        } else if ch.is_alphanumeric() {
            out.extend(ch.to_lowercase());
        }
    }
    out
}

fn replace_dict_span(span: &str, table: &std::collections::HashMap<String, String>) -> String {
    let normalized = dict_norm(span);
    if let Some(replacement) = table.get(&normalized) {
        return replacement.clone();
    }
    // 旧版从前往后尝试切掉 1..min(4, 字数) 个字符，剩余后缀能命中就只替换后缀。
    let boundaries: Vec<usize> = span.char_indices().map(|(i, _)| i).collect();
    for cut in 1..boundaries.len().min(4) {
        let byte_index = boundaries[cut];
        let suffix = &span[byte_index..];
        if let Some(replacement) = table.get(&dict_norm(suffix)) {
            let mut out = String::with_capacity(span.len() + replacement.len());
            out.push_str(&span[..byte_index]);
            out.push_str(replacement);
            return out;
        }
    }
    span.to_string()
}

/// 热词替换，对齐旧版 `_dict_words` + `apply_dict`（dictate.py:1068-1105）：
/// - 词表来自热词数组（每项也可含 `,`/`，`/`、`/`换行` 分隔），只保留含 ASCII
///   字母的词；归一化后长度 ≥3 才进表，同一归一形只保留最靠前的一条。
/// - 只替换 `_LATIN_SPAN` 形态的片段：`[A-Za-z0-9\-_.零〇一二三四五六七八九]`
///   起始，后续允许一个 ASCII 空格再接同类字符。因此 `audio cpp`、`R2-T2`、
///   `AudioCpp` 都能整段命中并替换成词典写法；更长的连续拉丁串不拆词。
#[must_use]
pub fn apply_dict(text: &str, hotwords: &[String]) -> String {
    if text.is_empty() || hotwords.is_empty() {
        return text.to_string();
    }
    let raw = hotwords.join(",");
    let raw = raw.replace('，', ",").replace('、', ",").replace('\n', ",");
    let mut table = std::collections::HashMap::new();
    for word in raw.split(',').map(str::trim).filter(|word| !word.is_empty()) {
        if !word.chars().any(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        let normalized = dict_norm(word);
        if normalized.chars().count() >= 3 {
            table.entry(normalized).or_insert_with(|| word.to_string());
        }
    }
    if table.is_empty() {
        return text.to_string();
    }

    let mut out = String::with_capacity(text.len());
    let mut iter = text.char_indices().peekable();
    while let Some(&(start, ch)) = iter.peek() {
        if !is_dict_span_char(ch) {
            out.push(ch);
            iter.next();
            continue;
        }
        let mut end = start + ch.len_utf8();
        iter.next();
        loop {
            match iter.peek().copied() {
                Some((index, next)) if is_dict_span_char(next) => {
                    end = index + next.len_utf8();
                    iter.next();
                }
                Some((space_index, ' ')) => {
                    // 只有“单个空格 + 合法字符”才属于同一个拉丁片段。
                    let after = text[space_index + 1..].chars().next();
                    if let Some(next) = after.filter(|c| is_dict_span_char(*c)) {
                        end = space_index + 1 + next.len_utf8();
                        iter.next(); // consume the single space
                        iter.next(); // consume the following char
                    } else {
                        break;
                    }
                }
                _ => break,
            }
        }
        out.push_str(&replace_dict_span(&text[start..end], &table));
    }
    out
}

/// 把字符串切成不拆 UTF-16 代理对的块，供 SendInput Unicode 注入。
#[must_use]
pub fn utf16_chunks(text: &str, max_units: usize) -> Vec<Vec<u16>> {
    let max_units = max_units.max(2);
    let mut chunks = Vec::new();
    let mut current = Vec::with_capacity(max_units);
    let mut buf = [0u16; 2];
    for ch in text.chars() {
        let units = ch.encode_utf16(&mut buf);
        if !current.is_empty() && current.len() + units.len() > max_units {
            chunks.push(std::mem::take(&mut current));
        }
        current.extend_from_slice(units);
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

/// 追加尾静音：在 PCM 末尾补 `seconds` 秒零样本（16 kHz 单声道 s16le 即每 0.1 秒 3200 字节）。
///
/// 对齐旧版 `add_tail_silence`（`dictate.py:667-675`）：原声判定通过后、封装 WAV 之前
/// 调用，让引擎最后一词不被截断。补零方向是**追加**，不是裁剪。
#[must_use]
pub fn append_tail_silence(pcm: &[u8], seconds: f64) -> Vec<u8> {
    let even = pcm.len() - (pcm.len() % 2);
    let mut out = Vec::with_capacity(even + BYTES_PER_SEC * 2);
    out.extend_from_slice(&pcm[..even]);
    if seconds > 0.0 {
        let frames = (16_000.0 * seconds).round() as usize;
        out.extend(std::iter::repeat(0u8).take(frames * 2));
    }
    out
}

/// 判断录音是否过短或全静音，返回错误描述标签（None 表示可转写）。
#[must_use]
pub fn classify_audio(pcm: &[u8]) -> Option<&'static str> {
    let duration = pcm.len() as f64 / BYTES_PER_SEC as f64;
    if duration < 0.25 {
        return Some("AUDIO_TOO_SHORT");
    }
    if rms_s16le(pcm) < RMS_SILENCE {
        return Some("AUDIO_SILENT");
    }
    None
}

/// 旧版 `_resample_to_16k_mono`（dictate.py:684-707）的 s16le 路径：
/// 多声道逐帧按“整数求和再向下整除声道数”混为单声道；采样率不同时按
/// `i * src / SR` 求源位置，线性插值后**截断转 i16**（不是四舍五入）；
/// 输出长度 `int(n * 16000 / src)`。采样率已是 16 kHz 时原样返回混音。
///
/// 输入字节数须为帧长 `2 * channels` 的整数倍，否则 `Err`。
pub fn resample_s16le_to_16k(bytes: &[u8], channels: u16, in_rate: u32) -> Result<Vec<u8>, String> {
    const OUT_RATE: u32 = 16_000;
    let ch = usize::from(channels.max(1));
    if in_rate == 0 {
        return Err("invalid input sample rate 0".to_string());
    }
    if bytes.len() % 2 != 0 {
        return Err("s16le input has odd byte length".to_string());
    }
    let samples: Vec<i32> = bytes
        .chunks_exact(2)
        .map(|c| i32::from(i16::from_le_bytes([c[0], c[1]])))
        .collect();
    if samples.len() % ch != 0 {
        return Err("s16le input byte length is not a multiple of frame size".to_string());
    }
    // 旧版 array 切片在末尾不足一帧时丢弃；这里按帧边界明确报错，正常录音不会出现半帧。
    let mono: Vec<i32> = samples
        .chunks_exact(ch)
        .map(|frame| frame.iter().sum::<i32>().div_euclid(ch as i32))
        .collect();
    if in_rate == OUT_RATE {
        return Ok(mono
            .into_iter()
            .flat_map(|v| i16::try_from(v.clamp(i32::from(i16::MIN), i32::from(i16::MAX))).unwrap_or(0).to_le_bytes())
            .collect());
    }
    let n_out = (mono.len() as u64 * OUT_RATE as u64 / in_rate as u64) as usize;
    let mut out = Vec::with_capacity(n_out * 2);
    for i in 0..n_out {
        let pos = i as f64 * in_rate as f64 / OUT_RATE as f64;
        let i0 = pos.floor() as usize;
        let i1 = (i0 + 1).min(mono.len().saturating_sub(1));
        let frac = pos - i0 as f64;
        let a = mono.get(i0).copied().unwrap_or(0);
        let b = mono.get(i1).copied().unwrap_or(0);
        let value = (a as f64 * (1.0 - frac) + b as f64 * frac).trunc();
        let clamped = value.clamp(i16::MIN as f64, i16::MAX as f64) as i16;
        out.extend_from_slice(&clamped.to_le_bytes());
    }
    Ok(out)
}

/// 线性降采样（f32 路径，供 cpal 采后重采样到 16 kHz）。
#[must_use]
pub fn resample_linear(input: &[f32], in_rate: u32, out_rate: u32) -> Vec<f32> {
    if in_rate == 0 || out_rate == 0 || input.is_empty() {
        return Vec::new();
    }
    if in_rate == out_rate {
        return input.to_vec();
    }
    let out_len = ((input.len() as u64 * out_rate as u64) / in_rate as u64) as usize;
    let ratio = in_rate as f64 / out_rate as f64;
    (0..out_len)
        .map(|i| {
            let pos = i as f64 * ratio;
            let idx = pos.floor() as usize;
            let frac = pos - idx as f64;
            let a = input[idx.min(input.len() - 1)];
            let b = input[(idx + 1).min(input.len() - 1)];
            a + (b - a) * frac as f32
        })
        .collect()
}

/// f32 立体声交错样本转单声道并进行简单增益归一（保留给采集层）。
#[must_use]
pub fn to_mono(samples: &[f32], channels: u16) -> Vec<f32> {
    if channels <= 1 {
        return samples.to_vec();
    }
    samples
        .chunks(channels as usize)
        .map(|ch| ch.iter().sum::<f32>() / ch.len() as f32)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm_with_tone(ms: u32, freq_hz: f32) -> Vec<u8> {
        let n = 16_000 * ms / 1000;
        let mut out = Vec::with_capacity(n as usize * 2);
        for i in 0..n {
            let t = i as f32 / 16_000.0;
            let v = (t * freq_hz * std::f32::consts::TAU).sin() * 4000.0;
            out.extend_from_slice(&(v as i16).to_le_bytes());
        }
        out
    }

    #[test]
    fn trim_keeps_voice_and_trims_tail() {
        let mut pcm = pcm_with_tone(500, 440.0);
        pcm.extend(std::iter::repeat(0u8).take(BYTES_PER_SEC)); // 1s silence
        let trimmed = trim_tail_silence(&pcm, RMS_SILENCE, TAIL_SILENCE_S);
        let len_s = trimmed.len() as f64 / BYTES_PER_SEC as f64;
        assert!(len_s >= 0.5 && len_s <= 0.9, "len_s={len_s}");
    }

    #[test]
    fn trim_all_silent_is_empty() {
        let pcm = vec![0u8; BYTES_PER_SEC];
        assert!(trim_tail_silence(&pcm, RMS_SILENCE, 0.3).is_empty());
    }

    #[test]
    fn dedup_double_handles_comma_and_halves() {
        assert_eq!(dedup_double("hello,hello"), "hello");
        assert_eq!(dedup_double("今天天气不错，今天天气不错"), "今天天气不错");
        assert_eq!(dedup_double("abc，def"), "abc，def");
        assert_eq!(dedup_double("你好世界你好世界"), "你好世界");
        assert_eq!(dedup_double("正常一句话"), "正常一句话");
    }

    #[test]
    fn apply_dict_matches_normalized_hotword() {
        let words = vec!["R2T2".to_string(), "audio cpp".to_string()];
        let out = apply_dict("用 r2-t2 和 AudioCpp 测试", &words);
        assert!(out.contains("R2T2"), "out={out}");
        assert!(out.contains("audio cpp"), "out={out}");
    }

    #[test]
    fn utf16_chunks_never_split_surrogate_pair() {
        let emoji = "😀"; // 2 UTF-16 units
        let chunks = utf16_chunks(&format!("a{emoji}b"), 2);
        assert_eq!(chunks, vec![vec![b'a' as u16], emoji.encode_utf16().collect::<Vec<_>>(), vec![b'b' as u16]]);
    }

    #[test]
    fn classify_short_and_silent() {
        assert_eq!(classify_audio(&pcm_with_tone(100, 440.0)), Some("AUDIO_TOO_SHORT"));
        // 旧版时长门限约 250 ms：220 ms 的信号视为过短。
        assert_eq!(classify_audio(&pcm_with_tone(220, 440.0)), Some("AUDIO_TOO_SHORT"));
        assert_eq!(classify_audio(&vec![0u8; BYTES_PER_SEC]), Some("AUDIO_SILENT"));
        assert_eq!(classify_audio(&pcm_with_tone(500, 440.0)), None);
    }

    #[test]
    fn append_tail_silence_appends_zeros_after_original_pcm() {
        let pcm = pcm_with_tone(500, 440.0);
        assert_eq!(pcm.len(), 16_000);
        let with_tail = append_tail_silence(&pcm, TAIL_SILENCE_S);
        assert_eq!(with_tail.len(), 25_600);
        assert_eq!(&with_tail[..pcm.len()], &pcm[..]);
        assert!(with_tail[pcm.len()..].iter().all(|b| *b == 0));
        // 关闭补齐时原样返回。
        assert_eq!(append_tail_silence(&pcm, 0.0), pcm);
    }

    #[test]
    fn resample_and_mono_basic() {
        let stereo = [0.5f32, 0.1, 0.3, 0.7];
        assert_eq!(to_mono(&stereo, 2), vec![0.3, 0.5]);
        let out = resample_linear(&[0.0, 1.0, 0.0, 1.0], 48_000, 16_000);
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn agc_boosts_quiet_audio_and_caps_gain() {
        let mut quiet = Vec::new();
        for i in 0..1600u32 {
            let v = ((i as f32 / 16000.0 * 440.0 * std::f32::consts::TAU).sin() * 120.0) as i16;
            quiet.extend_from_slice(&v.to_le_bytes());
        }
        let before = rms_s16le(&quiet);
        let after_pcm = auto_gain_s16le(&quiet);
        let after = rms_s16le(&after_pcm);
        assert!(before < AGC_RMS_MIN, "before={before}");
        let gain = after / before;
        assert!(gain > 2.0 && gain <= AGC_GAIN_MAX + 0.1, "gain={gain}");
        assert!(after <= AGC_RMS_TARGET * 1.15 + 20.0, "after={after}");
        // 近乎无声的极小信号最多放 12 倍，不会把底噪炸成目标音量。
        let tiny: Vec<u8> = (0..200u16).flat_map(|i| ((i % 7) as i16 - 3).to_le_bytes()).collect();
        let boosted = auto_gain_s16le(&tiny);
        assert!(rms_s16le(&boosted) <= rms_s16le(&tiny) * AGC_GAIN_MAX + 1.0);
    }

    #[test]
    fn agc_leaves_loud_audio_untouched() {
        let loud = pcm_with_tone(200, 440.0);
        assert!(rms_s16le(&loud) >= AGC_RMS_MIN);
        assert_eq!(auto_gain_s16le(&loud), loud);
    }
}
