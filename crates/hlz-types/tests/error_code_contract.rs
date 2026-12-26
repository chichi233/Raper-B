use hlz_types::ErrorCode;
use serde_json::Value;

fn all_variants() -> Vec<(&'static str, ErrorCode)> {
    vec![
        ("EngineUnreachable", ErrorCode::EngineUnreachable),
        ("EngineHttpError", ErrorCode::EngineHttpError),
        ("EngineBadResponse", ErrorCode::EngineBadResponse),
        ("AudioTooShort", ErrorCode::AudioTooShort),
        ("AudioSilent", ErrorCode::AudioSilent),
        ("RecordLimit", ErrorCode::RecordLimit),
        ("Cancelled", ErrorCode::Cancelled),
        ("InjectFailed", ErrorCode::InjectFailed),
        ("StorageFailed", ErrorCode::StorageFailed),
        ("InvalidInput", ErrorCode::InvalidInput),
    ]
}

#[test]
fn error_codes_match_frozen_contract_snapshot() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/error_codes.json")).expect("valid fixture");
    let rows = fixture["codes"].as_array().expect("codes array");
    let variants = all_variants();

    assert_eq!(
        rows.len(),
        variants.len(),
        "新增或删除错误码时，先确认 UI/日志契约再更新 error_codes.json"
    );
    for (row, (variant, value)) in rows.iter().zip(variants) {
        let code = row["code"].as_str().expect("code string");
        assert_eq!(row["variant"].as_str(), Some(variant));
        assert_eq!(value.as_str(), code, "as_str drift: {variant}");
        assert_eq!(value.to_string(), code, "Display drift: {variant}");

        // serde 线上格式是纯错误码字符串，不携带 Rust 变体名或本地化文案。
        let serialized = serde_json::to_value(&value).expect("serializable");
        assert_eq!(serialized, Value::String(code.to_string()));
        let roundtrip: ErrorCode =
            serde_json::from_value(serialized).expect("deserializable");
        assert_eq!(roundtrip, value, "serde roundtrip drift: {variant}");
    }
}
