use std::fmt::Write as _;

use serde_json::Value;

use crate::diff::{DiffReport, DiffStatus, DiffSummary};

pub trait ReportFormatter {
    fn format(&self, report: &DiffReport) -> String;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct TerminalFormatter;

impl TerminalFormatter {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    fn format_pointer(field: &str) -> String {
        let escaped = field.replace('~', "~0").replace('/', "~1");
        format!("/{escaped}")
    }

    fn format_value(value: Option<&Value>) -> String {
        match value {
            Some(Value::String(text)) => text.clone(),
            Some(other) => other.to_string(),
            None => "<kosong>".to_owned(),
        }
    }

    fn format_summary(summary: &DiffSummary) -> String {
        let mut parts = vec![
            format!("{} berubah", summary.changed()),
            format!("{} sama", summary.unchanged()),
        ];

        if summary.added() > 0 {
            parts.push(format!("{} baru", summary.added()));
        }

        if summary.removed() > 0 {
            parts.push(format!("{} hilang", summary.removed()));
        }

        format!("Ringkasan | {}", parts.join(", "))
    }
}

impl ReportFormatter for TerminalFormatter {
    fn format(&self, report: &DiffReport) -> String {
        let mut output = String::new();

        for entry in report.entries() {
            match entry.status() {
                DiffStatus::Changed {
                    field,
                    before,
                    after,
                } => {
                    let _ = writeln!(
                        output,
                        "{} | {} | {} → {} | berubah",
                        entry.id(),
                        Self::format_pointer(field),
                        Self::format_value(before.as_ref()),
                        Self::format_value(after.as_ref()),
                    );
                }
                DiffStatus::Unchanged => {
                    let _ = writeln!(output, "{} | tidak berubah", entry.id());
                }
                DiffStatus::Added { field, after } => {
                    let _ = writeln!(
                        output,
                        "{} | {} | {} | baru",
                        entry.id(),
                        Self::format_pointer(field),
                        Self::format_value(after.as_ref()),
                    );
                }
                DiffStatus::Removed { field, before } => {
                    let _ = writeln!(
                        output,
                        "{} | {} | {} | hilang",
                        entry.id(),
                        Self::format_pointer(field),
                        Self::format_value(before.as_ref()),
                    );
                }
            }
        }

        let _ = writeln!(output, "{}", Self::format_summary(report.summary()));
        output
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use crate::diff::{BatchComparator, FieldComparator};
    use crate::loader::JsonlBatchLoader;

    use super::*;

    #[test]
    fn formats_baseline_two_record_example() {
        let loader = JsonlBatchLoader::new();
        let baseline = loader
            .parse_reader(
                Cursor::new(
                    "{\"id\":\"T-01\",\"priority\":\"high\"}\n\
                     {\"id\":\"T-02\",\"priority\":\"low\"}\n",
                ),
                "baseline.jsonl",
            )
            .unwrap();
        let candidate = loader
            .parse_reader(
                Cursor::new(
                    "{\"id\":\"T-01\",\"priority\":\"low\"}\n\
                     {\"id\":\"T-02\",\"priority\":\"low\"}\n",
                ),
                "candidate.jsonl",
            )
            .unwrap();

        let report = FieldComparator::default().compare(&baseline, &candidate);
        let output = TerminalFormatter::new().format(&report);

        assert_eq!(
            output,
            "T-01 | /priority | high → low | berubah\n\
             T-02 | tidak berubah\n\
             Ringkasan | 1 berubah, 1 sama\n"
        );
    }

    #[test]
    fn formats_added_and_removed_records() {
        let loader = JsonlBatchLoader::new();
        let baseline = loader
            .parse_reader(
                Cursor::new("{\"id\":\"T-01\",\"priority\":\"high\"}\n"),
                "baseline.jsonl",
            )
            .unwrap();
        let candidate = loader
            .parse_reader(
                Cursor::new("{\"id\":\"T-02\",\"priority\":\"low\"}\n"),
                "candidate.jsonl",
            )
            .unwrap();

        let report = FieldComparator::default().compare(&baseline, &candidate);
        let output = TerminalFormatter::new().format(&report);

        assert_eq!(
            output,
            "T-01 | /priority | high | hilang\n\
             T-02 | /priority | low | baru\n\
             Ringkasan | 0 berubah, 0 sama, 1 baru, 1 hilang\n"
        );
    }
}
