use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempFile {
    dir: PathBuf,
    path: PathBuf,
}

impl TempFile {
    fn new(name: &str, content: &str) -> Self {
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
        "batchdiff 0.1.0\n"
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
