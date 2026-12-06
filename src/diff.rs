use std::collections::BTreeSet;

use serde_json::Value;

use crate::record::Batch;

#[derive(Debug, Clone, PartialEq)]
pub enum DiffStatus {
    Changed {
        field: String,
        before: Option<Value>,
        after: Option<Value>,
    },
    Unchanged,
    Added {
        field: String,
        after: Option<Value>,
    },
    Removed {
        field: String,
        before: Option<Value>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordDiff {
    id: String,
    status: DiffStatus,
}

impl RecordDiff {
    #[must_use]
    pub fn new(id: impl Into<String>, status: DiffStatus) -> Self {
        Self {
            id: id.into(),
            status,
        }
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    #[must_use]
    pub fn status(&self) -> &DiffStatus {
        &self.status
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DiffSummary {
    changed: usize,
    unchanged: usize,
    added: usize,
    removed: usize,
}

impl DiffSummary {
    #[must_use]
    pub const fn changed(&self) -> usize {
        self.changed
    }

    #[must_use]
    pub const fn unchanged(&self) -> usize {
        self.unchanged
    }

    #[must_use]
    pub const fn added(&self) -> usize {
        self.added
    }

    #[must_use]
    pub const fn removed(&self) -> usize {
        self.removed
    }

    fn record(&mut self, status: &DiffStatus) {
        match status {
            DiffStatus::Changed { .. } => self.changed += 1,
            DiffStatus::Unchanged => self.unchanged += 1,
            DiffStatus::Added { .. } => self.added += 1,
            DiffStatus::Removed { .. } => self.removed += 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiffReport {
    entries: Vec<RecordDiff>,
    summary: DiffSummary,
}

impl DiffReport {
    #[must_use]
    pub fn new(entries: Vec<RecordDiff>, summary: DiffSummary) -> Self {
        Self { entries, summary }
    }

    #[must_use]
    pub fn entries(&self) -> &[RecordDiff] {
        &self.entries
    }

    #[must_use]
    pub const fn summary(&self) -> &DiffSummary {
        &self.summary
    }
}

pub trait BatchComparator {
    fn compare(&self, baseline: &Batch, candidate: &Batch) -> DiffReport;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldComparator {
    field: String,
}

impl FieldComparator {
    #[must_use]
    pub fn new(field: impl Into<String>) -> Self {
        Self {
            field: field.into(),
        }
    }

    #[must_use]
    pub fn field(&self) -> &str {
        &self.field
    }
}

impl Default for FieldComparator {
    fn default() -> Self {
        Self::new("priority")
    }
}

impl BatchComparator for FieldComparator {
    fn compare(&self, baseline: &Batch, candidate: &Batch) -> DiffReport {
        let all_ids: BTreeSet<&str> = baseline.ids().chain(candidate.ids()).collect();
        let mut entries = Vec::with_capacity(all_ids.len());
        let mut summary = DiffSummary::default();

        for id in all_ids {
            let status = match (baseline.get(id), candidate.get(id)) {
                (Some(base), Some(cand)) => {
                    let before = base.field(&self.field);
                    let after = cand.field(&self.field);
                    if before == after {
                        DiffStatus::Unchanged
                    } else {
                        DiffStatus::Changed {
                            field: self.field.clone(),
                            before: before.cloned(),
                            after: after.cloned(),
                        }
                    }
                }
                (None, Some(cand)) => DiffStatus::Added {
                    field: self.field.clone(),
                    after: cand.field(&self.field).cloned(),
                },
                (Some(base), None) => DiffStatus::Removed {
                    field: self.field.clone(),
                    before: base.field(&self.field).cloned(),
                },
                (None, None) => continue,
            };

            summary.record(&status);
            entries.push(RecordDiff::new(id, status));
        }

        DiffReport::new(entries, summary)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use crate::loader::JsonlBatchLoader;

    use super::*;

    fn load_batch(jsonl: &str) -> Batch {
        JsonlBatchLoader::new()
            .parse_reader(Cursor::new(jsonl), "test.jsonl")
            .unwrap()
    }

    #[test]
    fn detects_changed_unchanged_added_and_removed() {
        let baseline = load_batch(
            "{\"id\":\"T-01\",\"priority\":\"high\"}\n\
             {\"id\":\"T-02\",\"priority\":\"low\"}\n\
             {\"id\":\"T-04\",\"priority\":\"urgent\"}\n",
        );
        let candidate = load_batch(
            "{\"id\":\"T-01\",\"priority\":\"low\"}\n\
             {\"id\":\"T-02\",\"priority\":\"low\"}\n\
             {\"id\":\"T-03\",\"priority\":\"medium\"}\n",
        );

        let report = FieldComparator::default().compare(&baseline, &candidate);

        assert_eq!(report.summary().changed(), 1);
        assert_eq!(report.summary().unchanged(), 1);
        assert_eq!(report.summary().added(), 1);
        assert_eq!(report.summary().removed(), 1);
        assert_eq!(report.entries().len(), 4);
        assert_eq!(report.entries()[0].id(), "T-01");
        assert!(matches!(
            report.entries()[0].status(),
            DiffStatus::Changed { .. }
        ));
        assert_eq!(report.entries()[1].id(), "T-02");
        assert!(matches!(
            report.entries()[1].status(),
            DiffStatus::Unchanged
        ));
        assert_eq!(report.entries()[2].id(), "T-03");
        assert!(matches!(
            report.entries()[2].status(),
            DiffStatus::Added { .. }
        ));
        assert_eq!(report.entries()[3].id(), "T-04");
        assert!(matches!(
            report.entries()[3].status(),
            DiffStatus::Removed { .. }
        ));
    }

    #[test]
    fn detects_missing_target_field_changes() {
        let baseline = load_batch("{\"id\":\"T-01\"}\n");
        let candidate = load_batch("{\"id\":\"T-01\",\"priority\":\"high\"}\n");

        let report = FieldComparator::default().compare(&baseline, &candidate);

        assert_eq!(report.summary().changed(), 1);
        assert_eq!(
            report.entries()[0].status(),
            &DiffStatus::Changed {
                field: "priority".into(),
                before: None,
                after: Some(Value::String("high".into())),
            }
        );
    }
}
