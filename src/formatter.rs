use std::borrow::Cow;
use std::fmt::Write as _;

use serde_json::Value;

use crate::diff::{DiffReport, DiffStatus, DiffSummary};

pub trait ReportFormatter {
    fn format(&self, report: &DiffReport) -> String;
}

pub(crate) fn escape_control(raw: &str) -> Cow<'_, str> {
    if !raw.chars().any(char::is_control) {
        return Cow::Borrowed(raw);
    }
    let mut escaped = String::with_capacity(raw.len() + 8);
    for c in raw.chars() {
        if c.is_control() {
            let _ = write!(escaped, "\\u{:04x}", u32::from(c));
        } else {
            escaped.push(c);
        }
    }
    Cow::Owned(escaped)
}

fn format_value(value: Option<&Value>) -> String {
    match value {
        Some(value) => escape_control(&value.to_string()).into_owned(),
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
            let id = escape_control(entry.id());
            match entry.status() {
                DiffStatus::Changed(changes) => {
                    for change in changes {
                        let _ = writeln!(
                            output,
                            "{id} | {} | {} → {} | changed",
                            escape_control(change.pointer()),
                            format_value(change.before()),
                            format_value(change.after()),
                        );
                    }
                }
                DiffStatus::Unchanged => {
                    let _ = writeln!(output, "{id} | unchanged");
                }
                DiffStatus::Added(snapshots) => {
                    if snapshots.is_empty() {
                        let _ = writeln!(output, "{id} | added");
                    } else {
                        for snapshot in snapshots {
                            let _ = writeln!(
                                output,
                                "{id} | {} | {} | added",
                                escape_control(snapshot.pointer()),
                                format_value(Some(snapshot.value())),
                            );
                        }
                    }
                }
                DiffStatus::Removed(snapshots) => {
                    if snapshots.is_empty() {
                        let _ = writeln!(output, "{id} | removed");
                    } else {
                        for snapshot in snapshots {
                            let _ = writeln!(
                                output,
                                "{id} | {} | {} | removed",
                                escape_control(snapshot.pointer()),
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
        let cleaned = escape_control(raw).replace('|', "\\|");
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
            "T-01 | /priority | \"high\" → \"low\" | changed\n\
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
             | `T-01` | `/label` | `\"a\\|b\"` | `\"c\\|d\"` | changed |\n\
             | `T-02` | `/label` | - | `\"new\"` | added |\n\
             \n\
             **Summary:** 1 changed, 0 unchanged, 1 added\n"
        );
    }

    #[test]
    fn format_value_round_trips_tricky_values() {
        let values: Vec<Value> = serde_json::from_str(
            r#"["", "<missing>", "1", "true", "null", " x ", "a\nb", "\u001b[31m", "\u007f",
                "\u009b", "a|b", "`", "☕", 1, 1.0, -3, 18446744073709551615, null, true, [], {},
                {"a/b": {"m~n": [1, "x\ny"]}}]"#,
        )
        .unwrap();
        for value in values {
            let shown = format_value(Some(&value));
            assert_eq!(
                serde_json::from_str::<Value>(&shown).unwrap(),
                value,
                "{shown}"
            );
            assert!(!shown.chars().any(char::is_control), "{shown:?}");
        }
    }

    #[test]
    fn format_value_marks_missing_without_quotes() {
        assert_eq!(format_value(None), "<missing>");
        assert_eq!(
            format_value(Some(&Value::from("<missing>"))),
            "\"<missing>\""
        );
    }

    #[test]
    fn escape_control_escapes_c0_del_and_c1() {
        assert_eq!(
            escape_control("a\nb\u{7f}c\u{9b}"),
            "a\\u000ab\\u007fc\\u009b"
        );
        assert!(matches!(
            escape_control("plain ☕"),
            Cow::Borrowed("plain ☕")
        ));
    }

    #[test]
    fn keeps_each_change_on_one_line_with_control_chars_in_id_and_key() {
        let loader = JsonlBatchLoader::new();
        let baseline = loader
            .parse_reader(
                Cursor::new("{\"id\":\"T\\n01\",\"k\\ney\":\"a\"}\n"),
                "a.jsonl",
            )
            .unwrap();
        let candidate = loader
            .parse_reader(
                Cursor::new("{\"id\":\"T\\n01\",\"k\\ney\":\"b\"}\n"),
                "b.jsonl",
            )
            .unwrap();
        let report = RecordComparator::default().compare(&baseline, &candidate);

        assert_eq!(
            TerminalFormatter::new().format(&report),
            "T\\u000a01 | /k\\u000aey | \"a\" → \"b\" | changed\n\
             Summary | 1 changed, 0 unchanged\n"
        );
        assert_eq!(
            MarkdownFormatter::new().format(&report).lines().nth(2),
            Some("| `T\\u000a01` | `/k\\u000aey` | `\"a\"` | `\"b\"` | changed |")
        );
    }
}
