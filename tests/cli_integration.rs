use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempFile {
    dir: PathBuf,
    path: PathBuf,
}

impl TempFile {
    fn new(name: &str, content: &str) -> Self {
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("ai-output-diff-test-{}-{seq}", std::process::id()));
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
    env!("CARGO_BIN_EXE_ai-output-diff")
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
fn handles_removed_and_custom_field() {
    let baseline = TempFile::new(
        "base.jsonl",
        "{\"id\":\"T-01\",\"severity\":\"p1\"}\n{\"id\":\"T-02\",\"severity\":\"p2\"}\n",
    );
    let candidate = TempFile::new("cand.jsonl", "{\"id\":\"T-01\",\"severity\":\"p0\"}\n");

    let output = Command::new(bin_path())
        .arg(baseline.path())
        .arg(candidate.path())
        .args(["--field", "severity"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "T-01 | /severity | p1 → p0 | berubah\n\
         T-02 | /severity | p2 | hilang\n\
         Ringkasan | 1 berubah, 0 sama, 1 hilang\n"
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
    assert!(stderr.contains("id duplikat 'T-01'"));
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
    assert!(stderr.contains("JSON tidak valid"));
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
    assert!(stderr.contains("field 'id' tidak ditemukan"));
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
    assert!(stderr.contains("gagal membaca"));
}

#[test]
fn exits_with_code_2_on_invalid_usage() {
    let output = Command::new(bin_path()).output().unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("Penggunaan:"));
}
