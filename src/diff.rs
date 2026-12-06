use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::record::{Batch, Record};

#[derive(Debug, Clone, PartialEq)]
pub struct FieldChange {
    pointer: String,
    before: Option<Value>,
    after: Option<Value>,
}

impl FieldChange {
    #[must_use]
    pub fn new(pointer: impl Into<String>, before: Option<Value>, after: Option<Value>) -> Self {
        Self {
            pointer: pointer.into(),
            before,
            after,
        }
    }

    #[must_use]
    pub fn pointer(&self) -> &str {
        &self.pointer
    }

    #[must_use]
    pub fn before(&self) -> Option<&Value> {
        self.before.as_ref()
    }

    #[must_use]
    pub fn after(&self) -> Option<&Value> {
        self.after.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldSnapshot {
    pointer: String,
    value: Value,
}

impl FieldSnapshot {
    #[must_use]
    pub fn new(pointer: impl Into<String>, value: Value) -> Self {
        Self {
            pointer: pointer.into(),
            value,
        }
    }

    #[must_use]
    pub fn pointer(&self) -> &str {
        &self.pointer
    }

    #[must_use]
    pub fn value(&self) -> &Value {
        &self.value
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DiffStatus {
    Changed(Vec<FieldChange>),
    Unchanged,
    Added(Vec<FieldSnapshot>),
    Removed(Vec<FieldSnapshot>),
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
            DiffStatus::Changed(_) => self.changed += 1,
            DiffStatus::Unchanged => self.unchanged += 1,
            DiffStatus::Added(_) => self.added += 1,
            DiffStatus::Removed(_) => self.removed += 1,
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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FieldFilter {
    included: BTreeSet<String>,
    ignored: BTreeSet<String>,
}

impl FieldFilter {
    #[must_use]
    pub fn new(
        included: impl IntoIterator<Item = String>,
        ignored: impl IntoIterator<Item = String>,
    ) -> Self {
        Self {
            included: included
                .into_iter()
                .map(|item| Self::normalize(&item))
                .collect(),
            ignored: ignored
                .into_iter()
                .map(|item| Self::normalize(&item))
                .collect(),
        }
    }

    fn normalize(raw: &str) -> String {
        let trimmed = raw.trim().trim_end_matches('/');
        if trimmed.starts_with('/') {
            trimmed.to_owned()
        } else {
            format!("/{trimmed}")
        }
    }

    fn pointer_matches(pointer: &str, rule: &str) -> bool {
        pointer == rule
            || pointer
                .strip_prefix(rule)
                .is_some_and(|rest| rest.starts_with('/'))
    }

    fn is_ancestor_of(pointer: &str, rule: &str) -> bool {
        rule.strip_prefix(pointer)
            .is_some_and(|rest| rest.starts_with('/'))
    }

    fn is_ignored(&self, pointer: &str) -> bool {
        self.ignored
            .iter()
            .any(|rule| Self::pointer_matches(pointer, rule))
    }

    fn is_included(&self, pointer: &str) -> bool {
        self.included.is_empty()
            || self
                .included
                .iter()
                .any(|rule| Self::pointer_matches(pointer, rule))
    }

    fn should_traverse(&self, pointer: &str) -> bool {
        if self.is_ignored(pointer) {
            return false;
        }
        self.is_included(pointer)
            || self
                .included
                .iter()
                .any(|rule| Self::is_ancestor_of(pointer, rule))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordComparator {
    filter: FieldFilter,
}

impl RecordComparator {
    #[must_use]
    pub fn new(filter: FieldFilter) -> Self {
        Self { filter }
    }

    #[must_use]
    pub fn for_field(field: impl Into<String>) -> Self {
        Self::new(FieldFilter::new([field.into()], []))
    }

    fn join_pointer(parent: &str, key: &str) -> String {
        let escaped = key.replace('~', "~0").replace('/', "~1");
        if parent.is_empty() {
            format!("/{escaped}")
        } else {
            format!("{parent}/{escaped}")
        }
    }

    fn diff_maps(
        &self,
        parent: &str,
        before_map: &Map<String, Value>,
        after_map: &Map<String, Value>,
        skip_id: bool,
        changes: &mut Vec<FieldChange>,
    ) {
        let keys: BTreeSet<&str> = before_map
            .keys()
            .chain(after_map.keys())
            .map(String::as_str)
            .filter(|key| !(skip_id && *key == "id"))
            .collect();

        for key in keys {
            let pointer = Self::join_pointer(parent, key);
            if !self.filter.should_traverse(&pointer) {
                continue;
            }

            let before = before_map.get(key);
            let after = after_map.get(key);

            match (before, after) {
                (Some(Value::Object(left)), Some(Value::Object(right)))
                    if !(left.is_empty() && right.is_empty()) =>
                {
                    self.diff_maps(&pointer, left, right, false, changes);
                }
                _ => {
                    if self.filter.is_included(&pointer) && before != after {
                        changes.push(FieldChange::new(pointer, before.cloned(), after.cloned()));
                    }
                }
            }
        }
    }

    fn collect_map_snapshots(
        &self,
        parent: &str,
        map: &Map<String, Value>,
        skip_id: bool,
        snapshots: &mut Vec<FieldSnapshot>,
    ) {
        let keys: BTreeSet<&str> = map
            .keys()
            .map(String::as_str)
            .filter(|key| !(skip_id && *key == "id"))
            .collect();

        for key in keys {
            let pointer = Self::join_pointer(parent, key);
            if !self.filter.should_traverse(&pointer) {
                continue;
            }

            if let Some(value) = map.get(key) {
                match value {
                    Value::Object(nested) if !nested.is_empty() => {
                        self.collect_map_snapshots(&pointer, nested, false, snapshots);
                    }
                    _ => {
                        if self.filter.is_included(&pointer) {
                            snapshots.push(FieldSnapshot::new(pointer, value.clone()));
                        }
                    }
                }
            }
        }
    }

    fn compare_records(&self, baseline: &Record, candidate: &Record) -> DiffStatus {
        let mut changes = Vec::new();
        self.diff_maps(
            "",
            baseline.fields(),
            candidate.fields(),
            true,
            &mut changes,
        );
        if changes.is_empty() {
            DiffStatus::Unchanged
        } else {
            DiffStatus::Changed(changes)
        }
    }

    fn snapshot_record(&self, record: &Record) -> Vec<FieldSnapshot> {
        let mut snapshots = Vec::new();
        self.collect_map_snapshots("", record.fields(), true, &mut snapshots);
        snapshots
    }
}

impl BatchComparator for RecordComparator {
    fn compare(&self, baseline: &Batch, candidate: &Batch) -> DiffReport {
        let all_ids: BTreeSet<&str> = baseline.ids().chain(candidate.ids()).collect();
        let mut entries = Vec::with_capacity(all_ids.len());
        let mut summary = DiffSummary::default();

        for id in all_ids {
            let status = match (baseline.get(id), candidate.get(id)) {
                (Some(base), Some(cand)) => self.compare_records(base, cand),
                (None, Some(cand)) => DiffStatus::Added(self.snapshot_record(cand)),
                (Some(base), None) => DiffStatus::Removed(self.snapshot_record(base)),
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

        let report = RecordComparator::default().compare(&baseline, &candidate);

        assert_eq!(report.summary().changed(), 1);
        assert_eq!(report.summary().unchanged(), 1);
        assert_eq!(report.summary().added(), 1);
        assert_eq!(report.summary().removed(), 1);
        assert_eq!(report.entries().len(), 4);
        assert_eq!(report.entries()[0].id(), "T-01");
        assert!(matches!(
            report.entries()[0].status(),
            DiffStatus::Changed(_)
        ));
        assert_eq!(report.entries()[1].id(), "T-02");
        assert!(matches!(
            report.entries()[1].status(),
            DiffStatus::Unchanged
        ));
        assert_eq!(report.entries()[2].id(), "T-03");
        assert!(matches!(report.entries()[2].status(), DiffStatus::Added(_)));
        assert_eq!(report.entries()[3].id(), "T-04");
        assert!(matches!(
            report.entries()[3].status(),
            DiffStatus::Removed(_)
        ));
    }

    #[test]
    fn diffs_nested_objects_and_supports_ignore_and_field_filters() {
        let baseline = load_batch(
            "{\"id\":\"T-01\",\"priority\":\"high\",\"meta\":{\"ts\":1,\"score\":0.8}}\n",
        );
        let candidate = load_batch(
            "{\"id\":\"T-01\",\"priority\":\"low\",\"meta\":{\"ts\":2,\"score\":0.9}}\n",
        );

        let all = RecordComparator::default().compare(&baseline, &candidate);
        let DiffStatus::Changed(all_changes) = all.entries()[0].status() else {
            panic!("expected changed");
        };
        let pointers: Vec<&str> = all_changes.iter().map(FieldChange::pointer).collect();
        assert_eq!(pointers, vec!["/meta/score", "/meta/ts", "/priority"]);

        let ignored_ts = RecordComparator::new(FieldFilter::new([], ["meta/ts".into()]))
            .compare(&baseline, &candidate);
        let DiffStatus::Changed(filtered_changes) = ignored_ts.entries()[0].status() else {
            panic!("expected changed");
        };
        let pointers: Vec<&str> = filtered_changes.iter().map(FieldChange::pointer).collect();
        assert_eq!(pointers, vec!["/meta/score", "/priority"]);

        let only_meta_score =
            RecordComparator::for_field("meta/score").compare(&baseline, &candidate);
        let DiffStatus::Changed(single_changes) = only_meta_score.entries()[0].status() else {
            panic!("expected changed");
        };
        assert_eq!(single_changes.len(), 1);
        assert_eq!(single_changes[0].pointer(), "/meta/score");
    }

    #[test]
    fn treats_record_as_unchanged_when_only_ignored_field_changes() {
        let baseline = load_batch("{\"id\":\"T-01\",\"priority\":\"high\",\"ts\":1}\n");
        let candidate = load_batch("{\"id\":\"T-01\",\"priority\":\"high\",\"ts\":2}\n");

        let comparator = RecordComparator::new(FieldFilter::new([], ["ts".into()]));
        let report = comparator.compare(&baseline, &candidate);

        assert_eq!(report.summary().changed(), 0);
        assert_eq!(report.summary().unchanged(), 1);
        assert!(matches!(
            report.entries()[0].status(),
            DiffStatus::Unchanged
        ));
    }

    #[test]
    fn detects_missing_field_addition_within_existing_record() {
        let baseline = load_batch("{\"id\":\"T-01\"}\n");
        let candidate = load_batch("{\"id\":\"T-01\",\"priority\":\"high\"}\n");

        let report = RecordComparator::default().compare(&baseline, &candidate);

        assert_eq!(report.summary().changed(), 1);
        assert_eq!(
            report.entries()[0].status(),
            &DiffStatus::Changed(vec![FieldChange::new(
                "/priority",
                None,
                Some(Value::String("high".into())),
            )])
        );
    }
}
