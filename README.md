# ai-output-diff

Compare two saved JSONL batches of AI extraction outputs by `id` locally—without re-running the model—and see exactly which fields changed before release.

## Why

Schema validators confirm JSON shape, and eval runners execute prompts end-to-end. When you already exported two JSONL batches (before and after a prompt or model change), you often just need a deterministic record-by-record diff by `id` that catches changed fields, added IDs, removed IDs, duplicate IDs, and broken JSON lines.

## Quick start

Requires [Rust](https://www.rust-lang.org/tools/install) (Edition 2024 / Rust 1.85+).

```bash
cargo run -- fixtures/baseline.jsonl fixtures/candidate.jsonl
```

Synthetic fixtures included in `fixtures/`:

```jsonl
{"id":"T-01","priority":"high"}
{"id":"T-02","priority":"low"}
```

```jsonl
{"id":"T-01","priority":"low"}
{"id":"T-02","priority":"low"}
{"id":"T-03","priority":"medium"}
```

Output:

```text
T-01 | /priority | high → low | changed
T-02 | unchanged
T-03 | /priority | medium | added
Summary | 1 changed, 1 unchanged, 1 added
```

## Usage

```bash
ai-output-diff <baseline.jsonl> <candidate.jsonl> [OPTIONS]
```

Options:

- `--field <path>`: Compare only the given field or nested JSON pointer (repeatable). When omitted, all non-`id` fields are compared recursively.
- `--ignore <path>`: Ignore the given field or nested JSON pointer such as `timestamp` or `meta/latency_ms` (repeatable; takes precedence over `--field`).
- `--format <text|markdown>`: Choose `text` (default) or `markdown` table output for pull requests.
- `-h, --help`: Print usage information.
- `-V, --version`: Print version.

Example Markdown output:

```bash
ai-output-diff fixtures/baseline.jsonl fixtures/candidate.jsonl --format markdown
```

```markdown
| ID | Field | Before | After | Status |
|---|---|---|---|---|
| `T-01` | `/priority` | `high` | `low` | changed |
| `T-02` | - | - | - | unchanged |
| `T-03` | `/priority` | - | `medium` | added |

**Summary:** 1 changed, 1 unchanged, 1 added
```

### Input rules and exit codes

- Input files must be JSONL (one JSON object per non-blank line) with a non-empty string `id` field and unique IDs within each file.
- Records are printed in deterministic sorted `id` order.
- Runs 100% locally with no network calls or telemetry.

| Exit code | Meaning |
|---|---|
| `0` | Valid comparison completed (you decide whether changes are regressions or intended), or `--help`/`--version` printed. |
| `1` | File or I/O error while reading input. |
| `2` | Invalid CLI arguments or invalid JSONL input (malformed JSON, non-object row, missing/invalid `id`, or duplicate `id`). |

## Install and build

```bash
cargo install --path .
```

Or build a standalone release binary:

```bash
cargo build --release
./target/release/ai-output-diff fixtures/baseline.jsonl fixtures/candidate.jsonl
```

Run tests:

```bash
cargo test
```

## How this compares to existing tools

- **[Promptfoo](https://www.promptfoo.dev/docs/guides/evaluate-json/)**: Full prompt evaluation runner with JSON assertions; great when executing prompts, heavier when you only want to diff two already-saved JSONL files locally.
- **[Ajv](https://github.com/ajv-validator/ajv)**: Fast JSON Schema validator; checks whether each record matches a schema, not how field values drifted between two batches.
- **Ad-hoc `jq` + `diff` scripts**: Flexible, but brittle when record order shifts, IDs are added/removed/duplicated, or a line contains broken JSON.

## License

MIT — see [LICENSE](LICENSE).
