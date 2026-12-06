use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use ai_output_diff::{DiffApp, DiffError, FieldComparator, JsonlBatchLoader, TerminalFormatter};

struct CliArgs {
    baseline: PathBuf,
    candidate: PathBuf,
    field: String,
}

impl CliArgs {
    const USAGE: &'static str =
        "Penggunaan: ai-output-diff <baseline.jsonl> <candidate.jsonl> [--field <nama>]";

    fn parse<I>(args: I) -> Result<Self, DiffError>
    where
        I: IntoIterator<Item = String>,
    {
        let mut iter = args.into_iter();
        let mut positional = Vec::new();
        let mut field = String::from("priority");
        let mut parse_flags = true;

        while let Some(arg) = iter.next() {
            if parse_flags && arg == "--" {
                parse_flags = false;
                continue;
            }

            if parse_flags && arg == "--field" {
                let value = iter
                    .next()
                    .ok_or_else(|| DiffError::Usage(Self::USAGE.to_owned()))?;
                if value.trim().is_empty() {
                    return Err(DiffError::Usage(
                        "nilai --field tidak boleh kosong".to_owned(),
                    ));
                }
                field = value;
                continue;
            }

            if parse_flags && let Some(value) = arg.strip_prefix("--field=") {
                if value.trim().is_empty() {
                    return Err(DiffError::Usage(
                        "nilai --field tidak boleh kosong".to_owned(),
                    ));
                }
                field = value.to_owned();
                continue;
            }

            if parse_flags && arg.starts_with('-') {
                return Err(DiffError::Usage(format!(
                    "opsi tidak dikenal '{arg}'. {}",
                    Self::USAGE
                )));
            }

            positional.push(PathBuf::from(arg));
        }

        if positional.len() != 2 {
            return Err(DiffError::Usage(Self::USAGE.to_owned()));
        }

        let mut paths = positional.into_iter();
        let baseline = paths.next().unwrap();
        let candidate = paths.next().unwrap();

        Ok(Self {
            baseline,
            candidate,
            field,
        })
    }
}

fn run_cli<I>(args: I) -> Result<String, DiffError>
where
    I: IntoIterator<Item = String>,
{
    let parsed = CliArgs::parse(args)?;
    let app = DiffApp::new(
        JsonlBatchLoader::new(),
        FieldComparator::new(parsed.field),
        TerminalFormatter::new(),
    );
    app.run(&parsed.baseline, &parsed.candidate)
}

fn main() -> ExitCode {
    match run_cli(env::args().skip(1)) {
        Ok(output) => {
            print!("{output}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{err}");
            err.exit_code()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_args() {
        let parsed = CliArgs::parse(["base.jsonl".into(), "cand.jsonl".into()]).unwrap();
        assert_eq!(parsed.baseline, PathBuf::from("base.jsonl"));
        assert_eq!(parsed.candidate, PathBuf::from("cand.jsonl"));
        assert_eq!(parsed.field, "priority");
    }

    #[test]
    fn parses_custom_field_flag() {
        let parsed = CliArgs::parse([
            "--field".into(),
            "severity".into(),
            "base.jsonl".into(),
            "cand.jsonl".into(),
        ])
        .unwrap();
        assert_eq!(parsed.field, "severity");

        let parsed_eq = CliArgs::parse([
            "base.jsonl".into(),
            "cand.jsonl".into(),
            "--field=label".into(),
        ])
        .unwrap();
        assert_eq!(parsed_eq.field, "label");
    }

    #[test]
    fn rejects_invalid_args() {
        assert!(CliArgs::parse(Vec::<String>::new()).is_err());
        assert!(CliArgs::parse(["only.jsonl".into()]).is_err());
        assert!(CliArgs::parse(["a".into(), "b".into(), "c".into()]).is_err());
        assert!(CliArgs::parse(["a".into(), "b".into(), "--bad".into()]).is_err());
        assert!(CliArgs::parse(["a".into(), "b".into(), "--field".into()]).is_err());
        assert!(CliArgs::parse(["a".into(), "b".into(), "--field=".into()]).is_err());
    }
}
