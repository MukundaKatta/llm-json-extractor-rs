# llm-json-extractor

[![CI](https://github.com/MukundaKatta/llm-json-extractor-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/MukundaKatta/llm-json-extractor-rs/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](#license)

Extract JSON from large-language-model (LLM) output that is wrapped in prose or
markdown fences.

LLMs frequently return JSON surrounded by explanatory text
(`Sure! Here is the answer: {...}`) or inside a markdown code block
(` ```json ... ``` `). This small, dependency-light crate strips that
surrounding noise and returns the parsed [`serde_json::Value`].

## Features

- Strips a leading/trailing markdown code fence (with or without a language tag).
- Finds the first valid JSON object `{...}` or array `[...]`, skipping any
  preamble or postamble text.
- Correctly ignores braces and brackets that appear **inside JSON strings**, so
  values like `{"tpl": "use {placeholder}"}` parse cleanly.
- Skips brace spans that look balanced but are not valid JSON (e.g. prose
  wrapped in braces) and keeps searching for real JSON later in the text.
- Extract a single value or **every** JSON value in source order.
- UTF-8 safe: multibyte characters in the surrounding prose never corrupt the
  extracted span.

## Installation

Add it to your `Cargo.toml`:

```toml
[dependencies]
llm-json-extractor = "0.1"
```

Or with cargo:

```sh
cargo add llm-json-extractor
```

## Usage

```rust
use llm_json_extractor::{extract_json, extract_all_json, contains_json};

fn main() {
    // 1. Pull JSON out of a chatty LLM response.
    let reply = r#"Sure! Here is the answer: {"name": "Alice", "age": 30} Hope that helps!"#;
    let value = extract_json(reply).expect("response contained JSON");
    assert_eq!(value["name"], "Alice");
    assert_eq!(value["age"], 30);

    // 2. Strip a markdown code fence automatically.
    let fenced = "```json\n{\"status\": \"ok\"}\n```";
    let value = extract_json(fenced).unwrap();
    assert_eq!(value["status"], "ok");

    // 3. Prose braces are ignored in favour of the real JSON.
    let messy = r#"As noted {see above} the result is {"answer": 42}."#;
    assert_eq!(extract_json(messy).unwrap()["answer"], 42);

    // 4. Collect every JSON value in a multi-part response.
    let multi = r#"step1: {"n": 1}; step2: {"n": 2}; step3: [3]"#;
    let all = extract_all_json(multi);
    assert_eq!(all.len(), 3);

    // 5. Cheap existence check.
    assert!(contains_json(reply));
    assert!(!contains_json("no json here"));
}
```

## API

All functions take a `&str` and operate on a fence-stripped, trimmed view of it.

| Function | Returns | Description |
| --- | --- | --- |
| `extract_json(text: &str)` | `Option<Value>` | The first valid JSON object or array in `text`, or `None` if there is none. |
| `extract_all_json(text: &str)` | `Vec<Value>` | Every valid JSON object/array, in source order (non-overlapping). Empty if none. |
| `clean_and_parse(text: &str)` | `Option<Value>` | Alias for `extract_json` — strip fences/prose and parse. |
| `contains_json(text: &str)` | `bool` | `true` if at least one parseable JSON value is present. |

`Value` is [`serde_json::Value`].

### Behaviour notes

- The whole (fence-stripped) text is tried first as a fast path, so input that
  is already pure JSON parses without scanning.
- Detection is structural: a candidate span is the text between a matching
  `{`/`}` or `[`/`]` pair, respecting quoted strings and `\`-escapes. Each
  candidate is then validated with `serde_json`.
- `extract_json` returns the first candidate that *parses*, not merely the
  first that *balances*.

## Development

```sh
cargo build
cargo test            # unit, integration and doc tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

## License

Licensed under the [MIT License](LICENSE).
