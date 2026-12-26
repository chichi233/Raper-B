use hlz_platform::classify_engine_failure;
use hlz_types::ErrorCode;
use serde_json::Value;

fn expected_code(code: &str) -> ErrorCode {
    serde_json::from_value(Value::String(code.to_string())).expect("known ErrorCode")
}

#[test]
fn engine_failure_classification_matches_snapshot() {
    let fixture: Value = serde_json::from_str(include_str!(
        "fixtures/engine_failure_codes.json"
    ))
    .expect("valid fixture");
    let cases = fixture["cases"].as_array().expect("cases array");
    assert_eq!(cases.len(), 9, "分类夹具被意外改动");
    for case in cases {
        let error = case["error"].as_str().expect("error string");
        let code = expected_code(case["code"].as_str().expect("code string"));
        assert_eq!(
            classify_engine_failure(error),
            code,
            "classification drift for {error:?}"
        );
    }
}
