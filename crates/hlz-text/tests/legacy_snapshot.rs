//! 旧版行为快照回归。
//!
//! `fixtures/legacy_parity.json` 由 `src/scripts/gen_legacy_fixtures.py` 从
//! 旧版 Python `dictate.py` 的纯函数直接生成，覆写测试
//! 不应手工改动快照；若旧版逻辑更新，重跑脚本即可。

use hlz_text::{apply_dict, dedup_double, resample_s16le_to_16k};
use serde::Deserialize;
use std::fs;

#[derive(Deserialize)]
struct Parity {
    dedup_double: Vec<DedupCase>,
    apply_dict: Vec<DictCase>,
    resample_s16le: Vec<ResampleCase>,
}

#[derive(Deserialize)]
struct DedupCase {
    input: String,
    expected: String,
}

#[derive(Deserialize)]
struct DictCase {
    text: String,
    hotwords: Vec<String>,
    expected: String,
}

#[derive(Deserialize)]
struct ResampleCase {
    name: String,
    channels: u16,
    in_rate: u32,
    input_s16le_hex: String,
    expected_s16le_hex: String,
}

fn parity() -> Parity {
    let raw = include_str!("fixtures/legacy_parity.json");
    serde_json::from_str(raw).expect("legacy fixture must be valid JSON")
}

fn from_hex(hex: &str) -> Vec<u8> {
    assert!(hex.len() % 2 == 0);
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn dedup_double_matches_legacy_snapshot() {
    let cases = parity().dedup_double;
    assert!(cases.len() >= 25, "snapshot unexpectedly small: {}", cases.len());
    for case in cases {
        let got = dedup_double(&case.input);
        assert_eq!(
            got, case.expected,
            "dedup_double({:?}) does not match legacy dictate.py",
            case.input
        );
    }
}

#[test]
fn apply_dict_matches_legacy_snapshot() {
    let cases = parity().apply_dict;
    assert!(cases.len() >= 40, "snapshot unexpectedly small: {}", cases.len());
    for case in cases {
        let got = apply_dict(&case.text, &case.hotwords);
        assert_eq!(
            got, case.expected,
            "apply_dict({:?}, {:?}) does not match legacy dictate.py",
            case.text, case.hotwords
        );
    }
}

#[test]
fn resample_matches_legacy_snapshot_byte_for_byte() {
    let cases = parity().resample_s16le;
    assert!(cases.len() >= 6, "snapshot unexpectedly small: {}", cases.len());
    for case in cases {
        let input = from_hex(&case.input_s16le_hex);
        let expected = from_hex(&case.expected_s16le_hex);
        let got = resample_s16le_to_16k(&input, case.channels, case.in_rate)
            .unwrap_or_else(|e| panic!("{}: {e}", case.name));
        assert_eq!(
            to_hex(&got),
            to_hex(&expected),
            "resample case {} must match legacy bytes",
            case.name
        );
    }
}

#[test]
fn resample_rejects_truncated_frames_instead_of_guessing() {
    let bytes = vec![1u8; 6]; // 3ch or odd half frame for 4-byte frames
    assert!(resample_s16le_to_16k(&bytes, 2, 48_000).is_err());
    assert!(resample_s16le_to_16k(&[1, 2, 3], 1, 48_000).is_err());
    assert!(resample_s16le_to_16k(&bytes, 0, 0).is_err());
}

#[test]
fn fixture_file_covers_all_gaps_seen_during_porting() {
    // Guard the fixture stays fresh and the ported code hasn't silently dropped rules.
    let text = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/legacy_parity.json"
    ))
    .unwrap();
    assert!(text.contains("用 r2-t2 和 AudioCpp 测试"));
    assert!(text.contains("hello,hello"));
    assert!(text.contains("stereo_44k_floor_mix"));
}
