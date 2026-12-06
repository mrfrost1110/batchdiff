# ai-output-diff

Compare two saved JSONL batches of AI extraction outputs by `id` locally—without re-running the model—and see which records changed before release.

## Why

Schema validation confirms output shape, and eval frameworks help when running prompts end-to-end. When you already exported two JSONL batches (before and after a prompt or model change), you often just need a deterministic record-by-record diff by `id` that catches changed values, added IDs, removed IDs, duplicate IDs, and broken JSON lines.

## Quick start

Requires [Rust](https://www.rust-lang.org/tools/install) (Edition 2024 / Rust 1.85+).

```bash
cargo run -- fixtures/baseline.jsonl fixtures/candidate.jsonl
```

Synthetic fixtures included in `fixtures/`:

```jsonl
# fixtures/baseline.jsonl
{"id":"T-01","priority":"high"}
{"id":"T-02","priority":"low"}

# fixtures/candidate.jsonl
{"id":"T-01","priority":"low"}
{"id":"T-02","priority":"low"}
{"id":"T-03","priority":"medium"}
```

Expected output:

```text
T-01 | /priority | high → low | berubah
T-02 | tidak berubah
T-03 | /priority | medium | baru
Ringkasan | 1 berubah, 1 sama, 1 baru
```

## Usage

```bash
ai-output-diff <baseline.jsonl> <candidate.jsonl> [--field <name>]
```

- `--field <name>` (optional): top-level JSON field to compare. Defaults to `priority`.
- Records are matched by top-level string `id` and printed in deterministic sorted `id` order.
- Blank lines are skipped while preserving original 1-based line numbers in error messages.
- Runs 100% locally; no network calls or data upload.

### Input rules and exit codes

| Exit code | Meaning |
|---|---|
| `0` | Valid comparison completed (report printed to stdout; you decide whether changes are regressions or intended). |
| `1` | File or I/O error while reading input. |
| `2` | Invalid CLI arguments or invalid JSONL input (malformed JSON, non-object row, missing/empty/non-string `id`, or duplicate `id` within a file). |

## Build and test

```bash
cargo test
cargo build --release
./target/release/ai-output-diff fixtures/baseline.jsonl fixtures/candidate.jsonl
```

## How this compares to existing tools

- **[Promptfoo](https://www.promptfoo.dev/docs/guides/evaluate-json/)**: Full prompt evaluation runner with JSON assertions; great when executing prompts, heavier if you only want to diff two already-saved JSONL files locally.
- **[Ajv](https://github.com/ajv-validator/ajv)**: Fast JSON Schema validator; checks whether each record matches a schema, not how field values drifted between two batches.
- **Ad-hoc `jq` + `diff` scripts**: Flexible, but brittle when record order shifts, IDs are added/removed/duplicated, or a line contains broken JSON.

## License

MIT — see [LICENSE](LICENSE).
