/*!
llm-json-extractor: extract JSON from LLM outputs that may contain preamble or postamble.

LLMs often wrap JSON in explanatory prose ("Here is the JSON: {...}") or
markdown fences (` ```json ... ``` `). This crate strips surrounding text and
extracts the first (or all) valid JSON value(s).

```rust
use llm_json_extractor::{extract_json, extract_all_json};
use serde_json::json;

let s = r#"Sure! Here is the answer: {"name": "Alice", "age": 30} Hope that helps!"#;
let v = extract_json(s).unwrap();
assert_eq!(v["name"], "Alice");
```
*/

use serde_json::Value;

// ---- strip markdown fences ------------------------------------------------

/// Strip a single markdown code fence block if present.
fn strip_fences(text: &str) -> &str {
    let trimmed = text.trim();
    // ```json ... ``` or ``` ... ```
    if trimmed.starts_with("```") {
        let after_open = &trimmed[3..];
        // Skip optional language tag on first line.
        let body = if let Some(nl) = after_open.find('\n') {
            &after_open[nl + 1..]
        } else {
            after_open
        };
        if let Some(close) = body.rfind("```") {
            return body[..close].trim();
        }
        return body.trim();
    }
    trimmed
}

// ---- find JSON spans ------------------------------------------------------

/// Find the byte range of the first complete JSON object or array in `text`.
fn find_first_json_span(text: &str) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    for (start, &b) in bytes.iter().enumerate() {
        if b == b'{' || b == b'[' {
            if let Some(end) = matching_end(text, start) {
                return Some((start, end));
            }
        }
    }
    None
}

/// Find all non-overlapping JSON spans in `text`.
fn find_all_json_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' || bytes[i] == b'[' {
            if let Some(end) = matching_end(text, i) {
                spans.push((i, end));
                i = end;
                continue;
            }
        }
        i += 1;
    }
    spans
}

/// Given a starting `{` or `[` at `start`, find the matching close byte.
/// Returns the index AFTER the closing bracket.
fn matching_end(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let open = bytes[start];
    let close = if open == b'{' { b'}' } else { b']' };
    let mut depth = 0i64;
    let mut in_string = false;
    let mut escape = false;
    let mut i = start;
    while i < bytes.len() {
        let b = bytes[i];
        if escape {
            escape = false;
        } else if in_string {
            if b == b'\\' {
                escape = true;
            } else if b == b'"' {
                in_string = false;
            }
        } else {
            match b {
                b'"' => in_string = true,
                c if c == open => depth += 1,
                c if c == close => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i + 1);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

// ---- public API -----------------------------------------------------------

/// Extract the first valid JSON value from `text`.
///
/// Strips markdown fences, then finds and parses the first `{...}` or `[...]` block.
pub fn extract_json(text: &str) -> Option<Value> {
    let stripped = strip_fences(text);
    // Try parsing the whole stripped text first (fast path).
    if let Ok(v) = serde_json::from_str::<Value>(stripped) {
        return Some(v);
    }
    // Find the first JSON span in the raw text.
    if let Some((start, end)) = find_first_json_span(stripped) {
        serde_json::from_str::<Value>(&stripped[start..end]).ok()
    } else {
        None
    }
}

/// Extract all valid JSON objects and arrays from `text`, in source order.
pub fn extract_all_json(text: &str) -> Vec<Value> {
    let stripped = strip_fences(text);
    find_all_json_spans(stripped)
        .into_iter()
        .filter_map(|(s, e)| serde_json::from_str::<Value>(&stripped[s..e]).ok())
        .collect()
}

/// Try to clean and parse `text` as JSON. Strips fences, leading/trailing prose.
pub fn clean_and_parse(text: &str) -> Option<Value> {
    extract_json(text)
}

/// True if `text` contains at least one parseable JSON object or array.
pub fn contains_json(text: &str) -> bool {
    extract_json(text).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pure_json_object() {
        let v = extract_json(r#"{"a": 1}"#).unwrap();
        assert_eq!(v["a"], 1);
    }

    #[test]
    fn json_with_preamble() {
        let v = extract_json(r#"Here you go: {"name": "Alice"}"#).unwrap();
        assert_eq!(v["name"], "Alice");
    }

    #[test]
    fn json_with_postamble() {
        let v = extract_json(r#"{"ok": true} That's all!"#).unwrap();
        assert_eq!(v["ok"], true);
    }

    #[test]
    fn json_with_both_preamble_and_postamble() {
        let v = extract_json(r#"Result: {"x": 42} Done."#).unwrap();
        assert_eq!(v["x"], 42);
    }

    #[test]
    fn markdown_fence_stripped() {
        let v = extract_json("```json\n{\"a\": 1}\n```").unwrap();
        assert_eq!(v["a"], 1);
    }

    #[test]
    fn plain_fence_stripped() {
        let v = extract_json("```\n{\"b\": 2}\n```").unwrap();
        assert_eq!(v["b"], 2);
    }

    #[test]
    fn json_array_extracted() {
        let v = extract_json(r#"Here: [1, 2, 3]"#).unwrap();
        assert_eq!(v, json!([1, 2, 3]));
    }

    #[test]
    fn no_json_returns_none() {
        assert!(extract_json("no json here").is_none());
    }

    #[test]
    fn extract_all_finds_multiple() {
        let text = r#"First: {"a": 1} then {"b": 2}"#;
        let all = extract_all_json(text);
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn nested_objects() {
        let v = extract_json(r#"Result: {"user": {"id": 1, "name": "Bob"}}"#).unwrap();
        assert_eq!(v["user"]["name"], "Bob");
    }

    #[test]
    fn contains_json_true() {
        assert!(contains_json(r#"sure: {"a": 1}"#));
    }

    #[test]
    fn contains_json_false() {
        assert!(!contains_json("no json here"));
    }

    #[test]
    fn clean_and_parse_same_as_extract() {
        let text = r#"Ok: {"x": 5}"#;
        assert_eq!(clean_and_parse(text), extract_json(text));
    }

    #[test]
    fn json_with_escaped_string() {
        let v = extract_json(r#"{"msg": "say \"hello\""}"#).unwrap();
        assert!(v["msg"].as_str().unwrap().contains("hello"));
    }

    #[test]
    fn unclosed_brace_returns_none() {
        assert!(extract_json(r#"{"a": 1"#).is_none());
    }

    #[test]
    fn extract_all_empty_when_no_json() {
        assert!(extract_all_json("nothing here").is_empty());
    }

    #[test]
    fn whitespace_only_returns_none() {
        assert!(extract_json("   \n  ").is_none());
    }

    #[test]
    fn bare_json_string_returns_none() {
        // Bare strings without quotes are not valid JSON.
        assert!(extract_json("hello world no json").is_none());
    }

    #[test]
    fn mixed_with_code_fence_and_prose() {
        let text = "I'll output this:\n```json\n{\"status\": \"ok\"}\n```\nDone.";
        let v = extract_json(text).unwrap();
        assert_eq!(v["status"], "ok");
    }
}
