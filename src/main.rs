use std::env;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use batchdiff::{
    DiffApp, DiffError, FieldFilter, JsonlBatchLoader, MarkdownFormatter, RecordComparator,
    TerminalFormatter,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputFormat {
    Text,
    Markdown,
}

impl OutputFormat {
    fn parse(raw: &str) -> Result<Self, DiffError> {
        match raw {
            "text" => Ok(Self::Text),
            "markdown" | "md" => Ok(Self::Markdown),
            _ => Err(DiffError::Usage(format!(
                "unsupported format '{raw}' (expected 'text' or 'markdown')"
            ))),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct CliArgs {
    baseline: PathBuf,
    candidate: PathBuf,
    fields: Vec<String>,
    ignored: Vec<String>,
    format: OutputFormat,
}

#[derive(Debug, PartialEq, Eq)]
enum CliCommand {
    Help,
    Version,
    Diff(CliArgs),
}

impl CliCommand {
    const USAGE: &'static str = "Usage: batchdiff <baseline.jsonl> <candidate.jsonl> [OPTIONS]\n\n\
Options:\n\
  --field <path>      Compare only the given field or nested pointer (repeatable)\n\
  --ignore <path>     Ignore the given field or nested pointer (repeatable)\n\
  --format <fmt>      Output format: text (default) or markdown\n\
  -h, --help          Show this help message\n\
  -V, --version       Show version\n";

    fn parse_non_empty(flag: &str, value: String) -> Result<String, DiffError> {
        if value.trim().is_empty() {
            return Err(DiffError::Usage(format!(
                "value for {flag} cannot be empty"
            )));
        }
        Ok(value)
    }

    fn parse<I>(args: I) -> Result<Self, DiffError>
    where
        I: IntoIterator<Item = String>,
    {
        let mut iter = args.into_iter();
        let mut positional = Vec::new();
        let mut fields = Vec::new();
        let mut ignored = Vec::new();
        let mut format = OutputFormat::Text;
        let mut parse_flags = true;

        while let Some(arg) = iter.next() {
            if parse_flags && arg == "--" {
                parse_flags = false;
                continue;
            }

            if parse_flags && (arg == "-h" || arg == "--help") {
                return Ok(Self::Help);
            }

            if parse_flags && (arg == "-V" || arg == "--version") {
                return Ok(Self::Version);
            }

            if parse_flags && arg == "--field" {
                let value = iter
                    .next()
                    .ok_or_else(|| DiffError::Usage("missing value for --field".to_owned()))?;
                fields.push(Self::parse_non_empty("--field", value)?);
                continue;
            }

            if parse_flags && let Some(value) = arg.strip_prefix("--field=") {
                fields.push(Self::parse_non_empty("--field", value.to_owned())?);
                continue;
            }

            if parse_flags && arg == "--ignore" {
                let value = iter
                    .next()
                    .ok_or_else(|| DiffError::Usage("missing value for --ignore".to_owned()))?;
                ignored.push(Self::parse_non_empty("--ignore", value)?);
                continue;
            }

            if parse_flags && let Some(value) = arg.strip_prefix("--ignore=") {
                ignored.push(Self::parse_non_empty("--ignore", value.to_owned())?);
                continue;
            }

            if parse_flags && arg == "--format" {
                let value = iter
                    .next()
                    .ok_or_else(|| DiffError::Usage("missing value for --format".to_owned()))?;
                format = OutputFormat::parse(&value)?;
                continue;
            }

            if parse_flags && let Some(value) = arg.strip_prefix("--format=") {
                format = OutputFormat::parse(value)?;
                continue;
            }

            if parse_flags && arg.starts_with('-') {
                return Err(DiffError::Usage(format!(
                    "unknown option '{arg}'\n\n{}",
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

        Ok(Self::Diff(CliArgs {
            baseline,
            candidate,
            fields,
            ignored,
            format,
        }))
    }
}

fn run_cli<I>(args: I) -> Result<String, DiffError>
where
    I: IntoIterator<Item = String>,
{
    match CliCommand::parse(args)? {
        CliCommand::Help => Ok(CliCommand::USAGE.to_owned()),
        CliCommand::Version => Ok(format!(
            "{} {}\n",
            env!("CARGO_PKG_NAME"),
            env!("CARGO_PKG_VERSION")
        )),
        CliCommand::Diff(parsed) => {
            let loader = JsonlBatchLoader::new();
            let comparator = RecordComparator::new(FieldFilter::new(parsed.fields, parsed.ignored));
            match parsed.format {
                OutputFormat::Text => DiffApp::new(loader, comparator, TerminalFormatter::new())
                    .run(&parsed.baseline, &parsed.candidate),
                OutputFormat::Markdown => {
                    DiffApp::new(loader, comparator, MarkdownFormatter::new())
                        .run(&parsed.baseline, &parsed.candidate)
                }
            }
        }
    }
}

fn write_stdout(output: &str) -> ExitCode {
    let mut stdout = io::stdout().lock();
    let result = stdout
        .write_all(output.as_bytes())
        .and_then(|()| stdout.flush());
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) if err.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("failed to write output: {err}");
            ExitCode::from(1)
        }
    }
}

fn main() -> ExitCode {
    match run_cli(env::args().skip(1)) {
        Ok(output) => write_stdout(&output),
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
        let cmd = CliCommand::parse(["base.jsonl".into(), "cand.jsonl".into()]).unwrap();
        assert_eq!(
            cmd,
            CliCommand::Diff(CliArgs {
                baseline: PathBuf::from("base.jsonl"),
                candidate: PathBuf::from("cand.jsonl"),
                fields: vec![],
                ignored: vec![],
                format: OutputFormat::Text,
            })
        );
    }

    #[test]
    fn parses_help_and_version() {
        assert_eq!(
            CliCommand::parse(["--help".into()]).unwrap(),
            CliCommand::Help
        );
        assert_eq!(CliCommand::parse(["-h".into()]).unwrap(), CliCommand::Help);
        assert_eq!(
            CliCommand::parse(["--version".into()]).unwrap(),
            CliCommand::Version
        );
        assert_eq!(
            CliCommand::parse(["-V".into()]).unwrap(),
            CliCommand::Version
        );
    }

    #[test]
    fn parses_filters_and_format() {
        let cmd = CliCommand::parse([
            "--field".into(),
            "priority".into(),
            "--field=meta/score".into(),
            "--ignore".into(),
            "timestamp".into(),
            "--ignore=meta/ts".into(),
            "--format".into(),
            "markdown".into(),
            "base.jsonl".into(),
            "cand.jsonl".into(),
        ])
        .unwrap();

        assert_eq!(
            cmd,
            CliCommand::Diff(CliArgs {
                baseline: PathBuf::from("base.jsonl"),
                candidate: PathBuf::from("cand.jsonl"),
                fields: vec!["priority".into(), "meta/score".into()],
                ignored: vec!["timestamp".into(), "meta/ts".into()],
                format: OutputFormat::Markdown,
            })
        );
    }

    #[test]
    fn rejects_invalid_args() {
        assert!(CliCommand::parse(Vec::<String>::new()).is_err());
        assert!(CliCommand::parse(["only.jsonl".into()]).is_err());
        assert!(CliCommand::parse(["a".into(), "b".into(), "c".into()]).is_err());
        assert!(CliCommand::parse(["a".into(), "b".into(), "--bad".into()]).is_err());
        assert!(CliCommand::parse(["a".into(), "b".into(), "--field".into()]).is_err());
        assert!(CliCommand::parse(["a".into(), "b".into(), "--field=".into()]).is_err());
        assert!(CliCommand::parse(["a".into(), "b".into(), "--ignore".into()]).is_err());
        assert!(CliCommand::parse(["a".into(), "b".into(), "--ignore=".into()]).is_err());
        assert!(CliCommand::parse(["a".into(), "b".into(), "--format=xml".into()]).is_err());
    }
}
