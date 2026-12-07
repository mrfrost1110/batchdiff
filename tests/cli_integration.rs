use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempFile {
    dir: PathBuf,
    path: PathBuf,
}

impl TempFile {
    fn new(name: &str, content: impl AsRef<[u8]>) -> Self {
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("batchdiff-test-{}-{seq}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, content).unwrap();
        Self { dir, path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn path_str(&self) -> &str {
        self.path.to_str().unwrap()
    }

    fn dir(&self) -> &Path {
        &self.dir
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_batchdiff")
}

fn manifest_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

fn run(args: &[&str]) -> Output {
    Command::new(bin_path()).args(args).output().unwrap()
}

fn fixture(name: &str) -> String {
    manifest_path("fixtures")
        .join(name)
        .to_str()
        .unwrap()
        .to_owned()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[test]
fn matches_fixture_expected_output() {
    let baseline = manifest_path("fixtures/baseline.jsonl");
    let candidate = manifest_path("fixtures/candidate.jsonl");
    let expected = fs::read_to_string(manifest_path("fixtures/expected.txt")).unwrap();

    let output = Command::new(bin_path())
        .arg(&baseline)
        .arg(&candidate)
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    assert!(output.stderr.is_empty());
}

#[test]
fn supports_markdown_output_and_ignore_filter() {
    let baseline = TempFile::new(
        "base.jsonl",
        "{\"id\":\"T-01\",\"priority\":\"high\",\"meta\":{\"ts\":1,\"score\":0.8}}\n\
         {\"id\":\"T-02\",\"priority\":\"low\",\"meta\":{\"ts\":1,\"score\":0.9}}\n",
    );
    let candidate = TempFile::new(
        "cand.jsonl",
        "{\"id\":\"T-01\",\"priority\":\"low\",\"meta\":{\"ts\":2,\"score\":0.8}}\n\
         {\"id\":\"T-02\",\"priority\":\"low\",\"meta\":{\"ts\":9,\"score\":0.9}}\n",
    );

    let output = Command::new(bin_path())
        .arg(baseline.path())
        .arg(candidate.path())
        .args(["--ignore", "meta/ts", "--format", "markdown"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "| ID | Field | Before | After | Status |\n\
         |---|---|---|---|---|\n\
         | `T-01` | `/priority` | `\"high\"` | `\"low\"` | changed |\n\
         | `T-02` | - | - | - | unchanged |\n\
         \n\
         **Summary:** 1 changed, 1 unchanged\n"
    );
}

#[test]
fn handles_removed_and_custom_field() {
    let baseline = TempFile::new(
        "base.jsonl",
        "{\"id\":\"T-01\",\"severity\":\"p1\",\"note\":\"old\"}\n\
         {\"id\":\"T-02\",\"severity\":\"p2\",\"note\":\"gone\"}\n",
    );
    let candidate = TempFile::new(
        "cand.jsonl",
        "{\"id\":\"T-01\",\"severity\":\"p0\",\"note\":\"changed\"}\n",
    );

    let output = Command::new(bin_path())
        .arg(baseline.path())
        .arg(candidate.path())
        .args(["--field", "severity"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "T-01 | /severity | \"p1\" → \"p0\" | changed\n\
         T-02 | /severity | \"p2\" | removed\n\
         Summary | 1 changed, 0 unchanged, 1 removed\n"
    );
}

#[test]
fn supports_help_and_version_flags() {
    let help = Command::new(bin_path()).arg("--help").output().unwrap();
    assert_eq!(help.status.code(), Some(0));
    assert!(
        String::from_utf8(help.stdout)
            .unwrap()
            .contains("Usage: batchdiff")
    );

    let version = Command::new(bin_path()).arg("--version").output().unwrap();
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(version.stdout).unwrap(),
        format!("batchdiff {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn exits_with_code_2_on_duplicate_id() {
    let baseline = TempFile::new(
        "dup.jsonl",
        "{\"id\":\"T-01\",\"priority\":\"high\"}\n{\"id\":\"T-01\",\"priority\":\"low\"}\n",
    );
    let candidate = TempFile::new("ok.jsonl", "{\"id\":\"T-01\",\"priority\":\"low\"}\n");

    let output = Command::new(bin_path())
        .arg(baseline.path())
        .arg(candidate.path())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("duplicate id 'T-01'"));
}

#[test]
fn exits_with_code_2_on_malformed_json() {
    let baseline = TempFile::new("bad.jsonl", "{\"id\":\"T-01\",\"priority\":\n");
    let candidate = TempFile::new("ok.jsonl", "{\"id\":\"T-01\",\"priority\":\"low\"}\n");

    let output = Command::new(bin_path())
        .arg(baseline.path())
        .arg(candidate.path())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("invalid JSON"));
}

#[test]
fn exits_with_code_2_on_missing_id() {
    let baseline = TempFile::new("noid.jsonl", "{\"priority\":\"high\"}\n");
    let candidate = TempFile::new("ok.jsonl", "{\"id\":\"T-01\",\"priority\":\"low\"}\n");

    let output = Command::new(bin_path())
        .arg(baseline.path())
        .arg(candidate.path())
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("missing 'id' field"));
}

#[test]
fn exits_with_code_1_on_missing_file() {
    let missing = manifest_path("fixtures/does-not-exist.jsonl");
    let candidate = manifest_path("fixtures/candidate.jsonl");

    let output = Command::new(bin_path())
        .arg(&missing)
        .arg(&candidate)
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("failed to read"));
}

#[test]
fn exits_with_code_2_on_invalid_usage() {
    let output = Command::new(bin_path()).output().unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("Usage:"));
}

#[test]
fn exits_quietly_when_stdout_is_closed_early() {
    let mut baseline_rows = String::new();
    for i in 0..5000 {
        baseline_rows.push_str(&format!("{{\"id\":\"R-{i:05}\",\"p\":\"a\"}}\n"));
    }
    let candidate_rows = baseline_rows.replace("\"a\"", "\"b\"");
    let baseline = TempFile::new("base.jsonl", &baseline_rows);
    let candidate = TempFile::new("cand.jsonl", &candidate_rows);

    let mut child = Command::new(bin_path())
        .arg(baseline.path())
        .arg(candidate.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn accepts_paths_after_double_dash() {
    let base = TempFile::new("-base.jsonl", "{\"id\":\"T-01\"}\n");
    let cand = TempFile::new("cand.jsonl", "{\"id\":\"T-01\"}\n");
    let run_in_dir = |args: &[&str]| {
        Command::new(bin_path())
            .current_dir(base.dir())
            .args(args)
            .output()
            .unwrap()
    };

    let with_dash = run_in_dir(&["--", "-base.jsonl", cand.path_str()]);
    assert_eq!(with_dash.status.code(), Some(0));
    assert_eq!(
        stdout(&with_dash),
        "T-01 | unchanged\nSummary | 0 changed, 1 unchanged\n"
    );

    let without_dash = run_in_dir(&["-base.jsonl", cand.path_str()]);
    assert_eq!(without_dash.status.code(), Some(2));
    assert!(stderr(&without_dash).contains("unknown option '-base.jsonl'"));
}

#[test]
fn accepts_md_alias_and_equals_forms() {
    let (base, cand) = (fixture("baseline.jsonl"), fixture("candidate.jsonl"));
    let expected = fs::read_to_string(fixture("expected.txt")).unwrap();

    let alias = run(&[&base, &cand, "--format=md"]);
    assert_eq!(alias.status.code(), Some(0));
    assert_eq!(
        stdout(&alias),
        stdout(&run(&[&base, &cand, "--format", "markdown"]))
    );
    assert_eq!(stdout(&run(&[&base, &cand, "--field=priority"])), expected);
    assert_eq!(
        stdout(&run(&[&base, &cand, "--ignore=priority"])),
        "T-01 | unchanged\nT-02 | unchanged\nT-03 | added\n\
         Summary | 0 changed, 2 unchanged, 1 added\n"
    );
}

#[test]
fn combines_repeated_field_and_ignore() {
    let base = TempFile::new(
        "base.jsonl",
        "{\"id\":\"T-01\",\"a\":1,\"b\":{\"x\":1,\"y\":1},\"c\":1}\n",
    );
    let cand = TempFile::new(
        "cand.jsonl",
        "{\"id\":\"T-01\",\"a\":2,\"b\":{\"x\":2,\"y\":2},\"c\":2}\n",
    );
    let out = run(&[
        base.path_str(),
        cand.path_str(),
        "--field",
        "a",
        "--field",
        "b",
        "--ignore",
        "b/y",
    ]);
    assert_eq!(
        stdout(&out),
        "T-01 | /a | 1 → 2 | changed\n\
         T-01 | /b/x | 1 → 2 | changed\n\
         Summary | 1 changed, 0 unchanged\n"
    );
}

#[test]
fn pins_pointer_escaping_and_filter_boundaries() {
    let base = TempFile::new(
        "base.jsonl",
        "{\"id\":\"T-01\",\"a/b\":1,\"m~n\":1,\"meta\":1,\"metadata\":1}\n",
    );
    let cand = TempFile::new(
        "cand.jsonl",
        "{\"id\":\"T-01\",\"a/b\":2,\"m~n\":2,\"meta\":2,\"metadata\":2}\n",
    );
    let (b, c) = (base.path_str(), cand.path_str());
    let row = |path: &str| format!("T-01 | {path} | 1 → 2 | changed\n");
    let summary = "Summary | 1 changed, 0 unchanged\n";

    assert_eq!(
        stdout(&run(&[b, c])),
        [row("/a~1b"), row("/meta"), row("/metadata"), row("/m~0n")].concat() + summary
    );
    assert_eq!(
        stdout(&run(&[b, c, "--field", "/a~1b"])),
        row("/a~1b") + summary
    );
    assert_eq!(
        stdout(&run(&[b, c, "--ignore", "meta"])),
        [row("/a~1b"), row("/metadata"), row("/m~0n")].concat() + summary
    );
}

#[test]
fn pins_value_comparison_rules() {
    let base = TempFile::new(
        "base.jsonl",
        "{\"id\":\"T-01\",\"tags\":[\"a\",\"b\"],\"n\":1,\"x\":null,\"s\":\"1\",\"u\":\"café ☕\"}\n",
    );
    let cand = TempFile::new(
        "cand.jsonl",
        "{\"id\":\"T-01\",\"tags\":[\"b\",\"a\"],\"n\":1.0,\"s\":1,\"u\":\"kopi ☕\"}\n",
    );
    assert_eq!(
        stdout(&run(&[base.path_str(), cand.path_str()])),
        "T-01 | /n | 1 → 1.0 | changed\n\
         T-01 | /s | \"1\" → 1 | changed\n\
         T-01 | /tags | [\"a\",\"b\"] → [\"b\",\"a\"] | changed\n\
         T-01 | /u | \"café ☕\" → \"kopi ☕\" | changed\n\
         T-01 | /x | null → <missing> | changed\n\
         Summary | 1 changed, 0 unchanged\n"
    );
}

#[test]
fn pins_id_matching_and_sorting() {
    let base = TempFile::new(
        "base.jsonl",
        "{\"id\":\"T-2\",\"p\":1}\n{\"id\":\"T-10\",\"p\":1}\n{\"id\":\"t-10\",\"p\":1}\n",
    );
    let cand = TempFile::new(
        "cand.jsonl",
        "{\"id\":\"T-2\",\"p\":1}\n{\"id\":\"T-10\",\"p\":1}\n{\"id\":\"T-10 \",\"p\":1}\n",
    );
    assert_eq!(
        stdout(&run(&[base.path_str(), cand.path_str()])),
        "T-10 | unchanged\n\
         T-10  | /p | 1 | added\n\
         T-2 | unchanged\n\
         t-10 | /p | 1 | removed\n\
         Summary | 0 changed, 2 unchanged, 1 added, 1 removed\n"
    );
}

#[test]
fn handles_empty_files() {
    let empty = TempFile::new("empty.jsonl", "");
    let out = run(&[empty.path_str(), empty.path_str()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(stdout(&out), "Summary | 0 changed, 0 unchanged\n");
}

#[test]
fn reads_bom_files_and_rejects_invalid_utf8() {
    let with_bom = format!(
        "\u{feff}{}",
        fs::read_to_string(fixture("baseline.jsonl")).unwrap()
    );
    let bom = TempFile::new("bom.jsonl", with_bom);
    let out = run(&[bom.path_str(), &fixture("candidate.jsonl")]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout(&out),
        fs::read_to_string(fixture("expected.txt")).unwrap()
    );

    let bad = TempFile::new("bad.jsonl", b"{\"id\":\"T-01\"}\n{\"id\":\"T-0\xff\"}\n");
    let out = run(&[bad.path_str(), &fixture("candidate.jsonl")]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("bad.jsonl:2: invalid JSON: invalid UTF-8"));
}

#[test]
fn exits_with_code_1_on_missing_candidate_or_directory() {
    let base = fixture("baseline.jsonl");
    let missing = run(&[&base, &fixture("does-not-exist.jsonl")]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(stderr(&missing).contains("failed to read"));

    let directory = run(&[&fixture(""), &base]);
    assert_eq!(directory.status.code(), Some(1));
    assert!(stderr(&directory).contains("failed to read"));
}

#[test]
fn exits_with_code_2_on_invalid_candidate_lines() {
    let base = fixture("baseline.jsonl");
    for (name, content, message) in [
        (
            "dup.jsonl",
            "{\"id\":\"T-01\",\"p\":1}\n{\"id\":\"T-01\",\"p\":2}\n",
            "dup.jsonl:2: duplicate id 'T-01'",
        ),
        (
            "arr.jsonl",
            "[1,2]\n",
            "arr.jsonl:1: each line must be a JSON object",
        ),
        (
            "numid.jsonl",
            "{\"id\":7}\n",
            "numid.jsonl:1: 'id' field must be a non-empty string",
        ),
        (
            "sur.jsonl",
            "{\"id\":\"T-01\",\"s\":\"\\ud800\"}\n",
            "sur.jsonl:1: invalid JSON",
        ),
    ] {
        let cand = TempFile::new(name, content);
        let out = run(&[&base, cand.path_str()]);
        assert_eq!(out.status.code(), Some(2), "{name}");
        assert!(out.stdout.is_empty(), "{name}");
        assert!(stderr(&out).contains(message), "{name}: {}", stderr(&out));
    }
}

#[test]
fn readme_examples_match_real_output() {
    let readme = fs::read_to_string(manifest_path("README.md")).unwrap();
    let (base, cand) = (fixture("baseline.jsonl"), fixture("candidate.jsonl"));
    let text = stdout(&run(&[&base, &cand]));
    let markdown = stdout(&run(&[&base, &cand, "--format", "markdown"]));
    assert!(
        readme.contains(&format!("```text\n{text}```")),
        "README text example is stale:\n{text}"
    );
    assert!(
        readme.contains(&format!("```markdown\n{markdown}```")),
        "README markdown example is stale:\n{markdown}"
    );
}

#[test]
fn escapes_control_characters_in_duplicate_id_errors() {
    let dup = TempFile::new(
        "dup.jsonl",
        "{\"id\":\"\\u001b[31mT\\n1\"}\n{\"id\":\"\\u001b[31mT\\n1\"}\n",
    );
    let out = run(&[dup.path_str(), &fixture("candidate.jsonl")]);
    let message = stderr(&out);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        message.contains("dup.jsonl:2: duplicate id '\\u001b[31mT\\u000a1'"),
        "{message:?}"
    );
    assert_eq!(message.lines().count(), 1, "{message:?}");
    assert!(
        !message.chars().any(|c| c.is_control() && c != '\n'),
        "{message:?}"
    );
}

#[test]
fn readme_states_the_declared_rust_version() {
    let readme = fs::read_to_string(manifest_path("README.md")).unwrap();
    let declared = env!("CARGO_PKG_RUST_VERSION");
    assert!(!declared.is_empty(), "Cargo.toml has no rust-version");
    assert!(
        readme.contains(&format!("Requires Rust {declared}+")),
        "README does not state Rust {declared}+"
    );
}
