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
    if let Some(after_open) = trimmed.strip_prefix("```") {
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

/// Find all candidate JSON spans whose brackets balance, in source order.
///
/// Unlike [`find_all_json_spans`], this yields *overlapping* candidates: it
/// considers every `{` / `[` as a potential start. This matters because the
/// first balanced span is not always valid JSON (e.g. prose wrapped in braces),
/// and a later candidate may be the real JSON value.
fn find_candidate_json_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    for (start, &b) in bytes.iter().enumerate() {
        if b == b'{' || b == b'[' {
            if let Some(end) = matching_end(text, start) {
                spans.push((start, end));
            }
        }
    }
    spans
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
/// Strips markdown fences, then finds and parses the first `{...}` or `[...]`
/// block that successfully parses as JSON.
///
/// If an early bracket span balances but is *not* valid JSON (for example,
/// prose that happens to be wrapped in braces), later candidate spans are
/// tried, so a valid JSON value appearing later in the text is still returned.
///
/// Returns [`None`] if no parseable JSON object or array is found.
///
/// # Examples
///
/// ```
/// use llm_json_extractor::extract_json;
///
/// let v = extract_json(r#"Here you go: {"name": "Alice"}"#).unwrap();
/// assert_eq!(v["name"], "Alice");
///
/// // A non-JSON brace span is skipped in favour of real JSON later on.
/// let v = extract_json(r#"Note {not json} but: {"a": 1}"#).unwrap();
/// assert_eq!(v["a"], 1);
///
/// assert!(extract_json("no json here").is_none());
/// ```
pub fn extract_json(text: &str) -> Option<Value> {
    let stripped = strip_fences(text);
    // Try parsing the whole stripped text first (fast path).
    if let Ok(v) = serde_json::from_str::<Value>(stripped) {
        return Some(v);
    }
    // Return the first candidate span that actually parses as JSON. The first
    // span whose brackets balance is not necessarily valid JSON, so we keep
    // looking until one parses (or we run out of candidates).
    find_candidate_json_spans(stripped)
        .into_iter()
        .find_map(|(start, end)| serde_json::from_str::<Value>(&stripped[start..end]).ok())
}

/// Extract every valid JSON object and array from `text`, in source order.
///
/// Spans are non-overlapping: once a value is consumed, scanning resumes after
/// its closing bracket. Bracket spans that balance but fail to parse as JSON are
/// silently skipped. The returned vector is empty when no JSON is found.
///
/// # Examples
///
/// ```
/// use llm_json_extractor::extract_all_json;
///
/// let all = extract_all_json(r#"First: {"a": 1} then {"b": 2}"#);
/// assert_eq!(all.len(), 2);
/// assert_eq!(all[0]["a"], 1);
/// assert_eq!(all[1]["b"], 2);
/// ```
pub fn extract_all_json(text: &str) -> Vec<Value> {
    let stripped = strip_fences(text);
    find_all_json_spans(stripped)
        .into_iter()
        .filter_map(|(s, e)| serde_json::from_str::<Value>(&stripped[s..e]).ok())
        .collect()
}

/// Clean `text` and parse it as JSON.
///
/// This is an alias for [`extract_json`]: it strips markdown fences and
/// surrounding prose, then returns the first valid JSON value.
///
/// # Examples
///
/// ```
/// use llm_json_extractor::clean_and_parse;
///
/// let v = clean_and_parse("```json\n{\"ok\": true}\n```").unwrap();
/// assert_eq!(v["ok"], true);
/// ```
pub fn clean_and_parse(text: &str) -> Option<Value> {
    extract_json(text)
}

/// Return `true` if `text` contains at least one parseable JSON object or array.
///
/// # Examples
///
/// ```
/// use llm_json_extractor::contains_json;
///
/// assert!(contains_json(r#"sure: {"a": 1}"#));
/// assert!(!contains_json("no json here"));
/// ```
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

    #[test]
    fn skips_non_json_brace_span_for_later_valid_json() {
        // Regression: the first balanced `{...}` span is prose, not JSON. The
        // real JSON appears later and must still be returned (previously this
        // returned None because only the first span was tried).
        let text = r#"Note {this is not json} but here: {"a": 1}"#;
        let v = extract_json(text).unwrap();
        assert_eq!(v["a"], 1);
    }

    #[test]
    fn unbalanced_leading_brace_then_valid_json() {
        // A stray opening brace that never closes should not prevent finding
        // the valid JSON value that follows it.
        let text = r#"price was {high but later {"b": 2}"#;
        let v = extract_json(text).unwrap();
        assert_eq!(v["b"], 2);
    }

    #[test]
    fn brace_inside_string_is_not_a_delimiter() {
        // Braces inside JSON string values must not confuse span detection.
        let v = extract_json(r#"out: {"tpl": "use {placeholder} here"}"#).unwrap();
        assert_eq!(v["tpl"], "use {placeholder} here");
    }

    #[test]
    fn array_of_objects_extracted() {
        let v = extract_json(r#"Result: [{"id": 1}, {"id": 2}]"#).unwrap();
        assert_eq!(v[0]["id"], 1);
        assert_eq!(v[1]["id"], 2);
    }

    #[test]
    fn unicode_preamble_does_not_break_offsets() {
        // Multibyte characters before the JSON must not cause a panic or a
        // wrong slice; the JSON should still parse correctly.
        let text = "Café ☕ résumé → {\"price\": 5}";
        let v = extract_json(text).unwrap();
        assert_eq!(v["price"], 5);
    }

    #[test]
    fn fence_with_language_tag_and_array() {
        let v = extract_json("```json\n[1, 2, 3]\n```").unwrap();
        assert_eq!(v, json!([1, 2, 3]));
    }

    #[test]
    fn extract_all_skips_invalid_spans() {
        let text = r#"{"a": 1} {not json} {"b": 2}"#;
        let all = extract_all_json(text);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0]["a"], 1);
        assert_eq!(all[1]["b"], 2);
    }

    #[test]
    fn whole_text_pure_array_fast_path() {
        let v = extract_json("[true, false, null]").unwrap();
        assert_eq!(v, json!([true, false, null]));
    }
}
