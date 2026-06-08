//! Integration tests that exercise the public API exactly as an external
//! consumer of the crate would (via `extern crate` linkage, not `super::*`).

use llm_json_extractor::{clean_and_parse, contains_json, extract_all_json, extract_json};
use serde_json::json;

#[test]
fn extracts_object_from_chatty_llm_output() {
    let output = "Sure! Here is the JSON you asked for:\n\
                  {\"name\": \"Ada\", \"age\": 36}\n\
                  Let me know if you need anything else.";
    let value = extract_json(output).expect("should find JSON");
    assert_eq!(value["name"], "Ada");
    assert_eq!(value["age"], 36);
}

#[test]
fn extracts_from_markdown_code_fence() {
    let output = "Result below:\n```json\n{\"status\": \"done\", \"items\": [1, 2]}\n```";
    let value = extract_json(output).expect("fenced JSON should parse");
    assert_eq!(value["status"], "done");
    assert_eq!(value["items"], json!([1, 2]));
}

#[test]
fn ignores_prose_braces_and_finds_real_json() {
    let output = r#"As noted {see above} the answer is {"answer": 42}."#;
    let value = extract_json(output).expect("real JSON should win over prose braces");
    assert_eq!(value["answer"], 42);
}

#[test]
fn extract_all_returns_every_value_in_order() {
    let output = r#"step1: {"n": 1}; step2: {"n": 2}; step3: [3]"#;
    let all = extract_all_json(output);
    assert_eq!(all.len(), 3);
    assert_eq!(all[0]["n"], 1);
    assert_eq!(all[1]["n"], 2);
    assert_eq!(all[2], json!([3]));
}

#[test]
fn contains_json_and_clean_and_parse_agree() {
    let with = r#"ok: {"a": 1}"#;
    let without = "just some prose, nothing structured";

    assert!(contains_json(with));
    assert!(!contains_json(without));

    assert_eq!(clean_and_parse(with), extract_json(with));
    assert!(clean_and_parse(without).is_none());
}

#[test]
fn handles_nested_and_escaped_content() {
    let output = r#"out: {"path": "C:\\tmp", "meta": {"deep": {"flag": true}}}"#;
    let value = extract_json(output).expect("nested/escaped JSON should parse");
    assert_eq!(value["path"], "C:\\tmp");
    assert_eq!(value["meta"]["deep"]["flag"], true);
}
