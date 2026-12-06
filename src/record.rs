use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::error::DiffError;

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    id: String,
    fields: Map<String, Value>,
}

impl Record {
    pub fn from_json_line(
        raw_line: &str,
        source_name: &str,
        line_number: usize,
    ) -> Result<Self, DiffError> {
        let parsed: Value =
            serde_json::from_str(raw_line).map_err(|err| DiffError::InvalidJson {
                source_name: source_name.to_owned(),
                line: line_number,
                message: err.to_string(),
            })?;

        let Value::Object(fields) = parsed else {
            return Err(DiffError::NonObjectRecord {
                source_name: source_name.to_owned(),
                line: line_number,
            });
        };

        let Some(id_value) = fields.get("id") else {
            return Err(DiffError::MissingId {
                source_name: source_name.to_owned(),
                line: line_number,
            });
        };

        let Some(id_str) = id_value.as_str() else {
            return Err(DiffError::InvalidId {
                source_name: source_name.to_owned(),
                line: line_number,
            });
        };

        if id_str.trim().is_empty() {
            return Err(DiffError::InvalidId {
                source_name: source_name.to_owned(),
                line: line_number,
            });
        }

        Ok(Self {
            id: id_str.to_owned(),
            fields,
        })
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    #[must_use]
    pub fn field(&self, name: &str) -> Option<&Value> {
        self.fields.get(name)
    }

    #[must_use]
    pub fn fields(&self) -> &Map<String, Value> {
        &self.fields
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Batch {
    records: BTreeMap<String, Record>,
}

impl Batch {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(
        &mut self,
        record: Record,
        source_name: &str,
        line_number: usize,
    ) -> Result<(), DiffError> {
        let id = record.id().to_owned();
        if self.records.contains_key(&id) {
            return Err(DiffError::DuplicateId {
                source_name: source_name.to_owned(),
                line: line_number,
                id,
            });
        }
        self.records.insert(id, record);
        Ok(())
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Record> {
        self.records.get(id)
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.records.keys().map(String::as_str)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.records.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_record() {
        let record =
            Record::from_json_line(r#"{"id":"T-01","priority":"high"}"#, "test.jsonl", 1).unwrap();
        assert_eq!(record.id(), "T-01");
        assert_eq!(
            record.field("priority"),
            Some(&Value::String("high".into()))
        );
    }

    #[test]
    fn rejects_invalid_json() {
        let err = Record::from_json_line("{broken", "test.jsonl", 3).unwrap_err();
        assert!(matches!(err, DiffError::InvalidJson { line: 3, .. }));
    }

    #[test]
    fn rejects_non_object_json() {
        let err = Record::from_json_line(r#"["T-01"]"#, "test.jsonl", 2).unwrap_err();
        assert!(matches!(err, DiffError::NonObjectRecord { line: 2, .. }));
    }

    #[test]
    fn rejects_missing_id() {
        let err = Record::from_json_line(r#"{"priority":"high"}"#, "test.jsonl", 1).unwrap_err();
        assert!(matches!(err, DiffError::MissingId { line: 1, .. }));
    }

    #[test]
    fn rejects_non_string_or_blank_id() {
        let err_num = Record::from_json_line(r#"{"id":123}"#, "test.jsonl", 1).unwrap_err();
        assert!(matches!(err_num, DiffError::InvalidId { line: 1, .. }));

        let err_blank = Record::from_json_line(r#"{"id":"   "}"#, "test.jsonl", 2).unwrap_err();
        assert!(matches!(err_blank, DiffError::InvalidId { line: 2, .. }));
    }

    #[test]
    fn rejects_duplicate_id_in_batch() {
        let mut batch = Batch::new();
        let first =
            Record::from_json_line(r#"{"id":"T-01","priority":"high"}"#, "test.jsonl", 1).unwrap();
        let second =
            Record::from_json_line(r#"{"id":"T-01","priority":"low"}"#, "test.jsonl", 2).unwrap();

        batch.insert(first, "test.jsonl", 1).unwrap();
        let err = batch.insert(second, "test.jsonl", 2).unwrap_err();
        assert!(matches!(
            err,
            DiffError::DuplicateId {
                line: 2,
                ref id,
                ..
            } if id == "T-01"
        ));
    }
}
