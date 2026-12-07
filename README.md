# batchdiff

Compare two JSONL files by record `id` and print field-level changes locally. Built in Rust for checking saved AI/LLM extraction batches before shipping a prompt or model change.

## Install

Requires Rust 1.88+ (edition 2024).

```bash
cargo install batchdiff
```

Or clone and run with the included fixtures:

```bash
git clone https://github.com/mrfrost1110/batchdiff.git
cd batchdiff
cargo run -- fixtures/baseline.jsonl fixtures/candidate.jsonl
```

## Example

`fixtures/baseline.jsonl`:

```jsonl
{"id":"T-01","priority":"high"}
{"id":"T-02","priority":"low"}
```

`fixtures/candidate.jsonl`:

```jsonl
{"id":"T-01","priority":"low"}
{"id":"T-02","priority":"low"}
{"id":"T-03","priority":"medium"}
```

Output:

```text
T-01 | /priority | "high" → "low" | changed
T-02 | unchanged
T-03 | /priority | "medium" | added
Summary | 1 changed, 1 unchanged, 1 added
```

## Usage

```bash
batchdiff <baseline.jsonl> <candidate.jsonl> [OPTIONS]
```

| Option | Description |
|---|---|
| `--field <path>` | Compare only this field or nested JSON pointer (repeatable). Defaults to all non-`id` fields. |
| `--ignore <path>` | Skip this field or nested JSON pointer, such as `timestamp` or `meta/latency_ms` (repeatable). |
| `--format <fmt>` | Output format: `text` (default) or `markdown`. |
| `-h, --help` | Print usage. |
| `-V, --version` | Print version. |

Markdown table output (`batchdiff fixtures/baseline.jsonl fixtures/candidate.jsonl --format markdown`):

```markdown
| ID | Field | Before | After | Status |
|---|---|---|---|---|
| `T-01` | `/priority` | `"high"` | `"low"` | changed |
| `T-02` | - | - | - | unchanged |
| `T-03` | `/priority` | - | `"medium"` | added |

**Summary:** 1 changed, 1 unchanged, 1 added
```

## Input format and exit codes

Each non-blank line must be a JSON object with a non-empty string `id`, and IDs must be unique within each file. Output is sorted by `id`. Everything runs locally with no network calls.

| Exit code | Meaning |
|---|---|
| `0` | Comparison finished, `--help`/`--version` printed, or the output pipe was closed early (for example by `head`). |
| `1` | File or I/O error. |
| `2` | Invalid arguments or invalid JSONL input (malformed JSON, invalid UTF-8, non-object line, missing/invalid `id`, or duplicate `id`). |

## Comparison rules

- Values are printed as JSON, so a number that became a string shows as `1 → "1"`. `<missing>` means the field does not exist in that file.
- `null` is a value, so `null → <missing>` counts as a change.
- Arrays are compared as whole values, so reordered items count as a change.
- `1` and `1.0` are different JSON numbers and count as a change.
- IDs must match exactly, including case and spaces. Output is sorted by ID as text, so `T-10` comes before `T-2`.
- A UTF-8 byte order mark (BOM) at the start of a line is ignored.
- Integers beyond 64 bits and decimals beyond 64-bit float precision are compared as floating-point numbers, so two different large numbers can show as unchanged.

## Related tools

[Promptfoo](https://www.promptfoo.dev/docs/guides/evaluate-json/) runs prompts and evaluates outputs end-to-end. [Ajv](https://github.com/ajv-validator/ajv) validates JSON against a schema. `batchdiff` only compares two already-saved JSONL files by `id`, without calling a model or setting up an eval config.

## Development

```bash
cargo test
cargo build --release
```

## License

MIT ([LICENSE](LICENSE))
