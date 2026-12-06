use std::fmt::Write as _;

use serde_json::Value;

use crate::diff::{DiffReport, DiffStatus, DiffSummary};

pub trait ReportFormatter {
    fn format(&self, report: &DiffReport) -> String;
}

fn format_value(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => "<missing>".to_owned(),
    }
}

fn summary_parts(summary: &DiffSummary) -> String {
    let mut parts = vec![
        format!("{} changed", summary.changed()),
        format!("{} unchanged", summary.unchanged()),
    ];

    if summary.added() > 0 {
        parts.push(format!("{} added", summary.added()));
    }

    if summary.removed() > 0 {
        parts.push(format!("{} removed", summary.removed()));
    }

    parts.join(", ")
}

#[derive(Debug, Default, Clone, Copy)]
pub struct TerminalFormatter;

impl TerminalFormatter {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl ReportFormatter for TerminalFormatter {
    fn format(&self, report: &DiffReport) -> String {
        let mut output = String::new();

        for entry in report.entries() {
            match entry.status() {
                DiffStatus::Changed(changes) => {
                    for change in changes {
                        let _ = writeln!(
                            output,
                            "{} | {} | {} → {} | changed",
                            entry.id(),
                            change.pointer(),
                            format_value(change.before()),
                            format_value(change.after()),
                        );
                    }
                }
                DiffStatus::Unchanged => {
                    let _ = writeln!(output, "{} | unchanged", entry.id());
                }
                DiffStatus::Added(snapshots) => {
                    if snapshots.is_empty() {
                        let _ = writeln!(output, "{} | added", entry.id());
                    } else {
                        for snapshot in snapshots {
                            let _ = writeln!(
                                output,
                                "{} | {} | {} | added",
                                entry.id(),
                                snapshot.pointer(),
                                format_value(Some(snapshot.value())),
                            );
                        }
                    }
                }
                DiffStatus::Removed(snapshots) => {
                    if snapshots.is_empty() {
                        let _ = writeln!(output, "{} | removed", entry.id());
                    } else {
                        for snapshot in snapshots {
                            let _ = writeln!(
                                output,
                                "{} | {} | {} | removed",
                                entry.id(),
                                snapshot.pointer(),
                                format_value(Some(snapshot.value())),
                            );
                        }
                    }
                }
            }
        }

        let _ = writeln!(output, "Summary | {}", summary_parts(report.summary()));
        output
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct MarkdownFormatter;

impl MarkdownFormatter {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    fn code_cell(raw: &str) -> String {
        let cleaned = raw.replace('|', "\\|").replace('\r', "").replace('\n', " ");
        let max_ticks = cleaned.split(|c| c != '`').map(str::len).max().unwrap_or(0);
        let fence = "`".repeat(max_ticks + 1);
        if cleaned.starts_with('`') || cleaned.ends_with('`') {
            format!("{fence} {cleaned} {fence}")
        } else {
            format!("{fence}{cleaned}{fence}")
        }
    }
}

impl ReportFormatter for MarkdownFormatter {
    fn format(&self, report: &DiffReport) -> String {
        let mut output = String::from(
            "| ID | Field | Before | After | Status |\n\
             |---|---|---|---|---|\n",
        );

        for entry in report.entries() {
            let id_cell = Self::code_cell(entry.id());
            match entry.status() {
                DiffStatus::Changed(changes) => {
                    for change in changes {
                        let _ = writeln!(
                            output,
                            "| {id_cell} | {} | {} | {} | changed |",
                            Self::code_cell(change.pointer()),
                            Self::code_cell(&format_value(change.before())),
                            Self::code_cell(&format_value(change.after())),
                        );
                    }
                }
                DiffStatus::Unchanged => {
                    let _ = writeln!(output, "| {id_cell} | - | - | - | unchanged |");
                }
                DiffStatus::Added(snapshots) => {
                    if snapshots.is_empty() {
                        let _ = writeln!(output, "| {id_cell} | - | - | - | added |");
                    } else {
                        for snapshot in snapshots {
                            let _ = writeln!(
                                output,
                                "| {id_cell} | {} | - | {} | added |",
                                Self::code_cell(snapshot.pointer()),
                                Self::code_cell(&format_value(Some(snapshot.value()))),
                            );
                        }
                    }
                }
                DiffStatus::Removed(snapshots) => {
                    if snapshots.is_empty() {
                        let _ = writeln!(output, "| {id_cell} | - | - | - | removed |");
                    } else {
                        for snapshot in snapshots {
                            let _ = writeln!(
                                output,
                                "| {id_cell} | {} | {} | - | removed |",
                                Self::code_cell(snapshot.pointer()),
                                Self::code_cell(&format_value(Some(snapshot.value()))),
                            );
                        }
                    }
                }
            }
        }

        let _ = writeln!(output, "\n**Summary:** {}", summary_parts(report.summary()));
        output
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use crate::diff::{BatchComparator, RecordComparator};
    use crate::loader::JsonlBatchLoader;

    use super::*;

    #[test]
    fn formats_terminal_output() {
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

        let report = RecordComparator::default().compare(&baseline, &candidate);
        let output = TerminalFormatter::new().format(&report);

        assert_eq!(
            output,
            "T-01 | /priority | high → low | changed\n\
             T-02 | unchanged\n\
             Summary | 1 changed, 1 unchanged\n"
        );
    }

    #[test]
    fn formats_markdown_output_and_escapes_pipes() {
        let loader = JsonlBatchLoader::new();
        let baseline = loader
            .parse_reader(
                Cursor::new("{\"id\":\"T-01\",\"label\":\"a|b\"}\n"),
                "baseline.jsonl",
            )
            .unwrap();
        let candidate = loader
            .parse_reader(
                Cursor::new(
                    "{\"id\":\"T-01\",\"label\":\"c|d\"}\n\
                     {\"id\":\"T-02\",\"label\":\"new\"}\n",
                ),
                "candidate.jsonl",
            )
            .unwrap();

        let report = RecordComparator::default().compare(&baseline, &candidate);
        let output = MarkdownFormatter::new().format(&report);

        assert_eq!(
            output,
            "| ID | Field | Before | After | Status |\n\
             |---|---|---|---|---|\n\
             | `T-01` | `/label` | `a\\|b` | `c\\|d` | changed |\n\
             | `T-02` | `/label` | - | `new` | added |\n\
             \n\
             **Summary:** 1 changed, 0 unchanged, 1 added\n"
        );
    }
}
