# llm-json-extractor

Extract JSON from LLM outputs that may contain surrounding prose or markdown fences.

Large language models frequently wrap their JSON answers in explanatory text
(`Here is the JSON: {...}`) or markdown code fences (` ```json ... ``` `). This
crate strips that surrounding noise and returns the first (or all) valid JSON
value(s) found in the text.

## Features

- Strips a single markdown code fence (` ```json ` or plain ` ``` `) before parsing.
- Fast path: attempts to parse the whole stripped text first.
- Falls back to scanning for the first balanced `{...}` object or `[...]` array.
- String- and escape-aware bracket matching, so braces inside string literals do
  not break span detection.
- Handles nested objects and arrays.
- Extract just the first value, or every JSON value in source order.

## Installation

Add the crate to your `Cargo.toml`:

```toml
[dependencies]
llm-json-extractor = "0.1"
serde_json = "1"
```

## Usage

```rust
use llm_json_extractor::{extract_json, extract_all_json, contains_json};
use serde_json::json;

// Extract the first JSON value, ignoring preamble and postamble.
let s = r#"Sure! Here is the answer: {"name": "Alice", "age": 30} Hope that helps!"#;
let v = extract_json(s).unwrap();
assert_eq!(v["name"], "Alice");

// Strip a markdown fence.
let fenced = "```json\n{\"status\": \"ok\"}\n```";
assert_eq!(extract_json(fenced).unwrap()["status"], "ok");

// Extract every JSON value found, in order.
let multi = r#"First: {"a": 1} then {"b": 2}"#;
let all = extract_all_json(multi);
assert_eq!(all.len(), 2);

// Cheap presence check.
assert!(contains_json(r#"sure: {"a": 1}"#));
assert!(!contains_json("no json here"));
```

## API

| Function | Returns | Description |
| --- | --- | --- |
| `extract_json(text)` | `Option<Value>` | First valid JSON object or array in `text`. |
| `extract_all_json(text)` | `Vec<Value>` | All valid JSON values, in source order. |
| `clean_and_parse(text)` | `Option<Value>` | Convenience alias for `extract_json`. |
| `contains_json(text)` | `bool` | Whether `text` contains at least one parseable JSON value. |

All functions return `serde_json::Value`, so you can index into the result or
deserialize it further with `serde_json::from_value`.

## Building and testing

```sh
cargo build
cargo test
```

## Tech stack

- Rust (edition 2021)
- [`serde_json`](https://crates.io/crates/serde_json) for parsing

## License

Licensed under the MIT License. See the `license` field in `Cargo.toml`.
