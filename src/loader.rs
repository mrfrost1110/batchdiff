use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};

use crate::error::DiffError;
use crate::record::{Batch, Record};

pub trait BatchLoader {
    fn load(&self, path: &Path) -> Result<Batch, DiffError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct JsonlBatchLoader;

impl JsonlBatchLoader {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    pub fn parse_reader<R: BufRead>(
        &self,
        reader: R,
        source_name: &str,
    ) -> Result<Batch, DiffError> {
        let mut batch = Batch::new();

        for (index, line_result) in reader.lines().enumerate() {
            let line_number = index + 1;
            let raw_line = match line_result {
                Ok(raw_line) => raw_line,
                Err(source) if source.kind() == io::ErrorKind::InvalidData => {
                    return Err(DiffError::InvalidJson {
                        source_name: source_name.to_owned(),
                        line: line_number,
                        message: "invalid UTF-8".to_owned(),
                    });
                }
                Err(source) => {
                    return Err(DiffError::Io {
                        path: PathBuf::from(source_name),
                        source,
                    });
                }
            };
            let line = raw_line.strip_prefix('\u{feff}').unwrap_or(&raw_line);

            if line.trim().is_empty() {
                continue;
            }

            let record = Record::from_json_line(line, source_name, line_number)?;
            batch.insert(record, source_name, line_number)?;
        }

        Ok(batch)
    }
}

impl BatchLoader for JsonlBatchLoader {
    fn load(&self, path: &Path) -> Result<Batch, DiffError> {
        let file = File::open(path).map_err(|source| DiffError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let reader = BufReader::new(file);
        let source_name = path.display().to_string();
        self.parse_reader(reader, &source_name)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use serde_json::Value;

    use super::*;

    #[test]
    fn skips_blank_lines_and_preserves_line_numbers() {
        let input = "\n{\"id\":\"T-01\",\"priority\":\"high\"}\n\n{bad\n";
        let loader = JsonlBatchLoader::new();
        let err = loader
            .parse_reader(Cursor::new(input), "memory.jsonl")
            .unwrap_err();
        assert!(matches!(err, DiffError::InvalidJson { line: 4, .. }));
    }

    #[test]
    fn loads_multiple_records() {
        let input =
            "{\"id\":\"T-02\",\"priority\":\"low\"}\n{\"id\":\"T-01\",\"priority\":\"high\"}\n";
        let loader = JsonlBatchLoader::new();
        let batch = loader
            .parse_reader(Cursor::new(input), "memory.jsonl")
            .unwrap();
        assert_eq!(batch.len(), 2);
        let ids: Vec<&str> = batch.ids().collect();
        assert_eq!(ids, vec!["T-01", "T-02"]);
    }

    #[test]
    fn strips_bom_at_line_start() {
        let input = "\u{feff}{\"id\":\"T-01\"}\n\u{feff}{\"id\":\"T-02\"}\n";
        let batch = JsonlBatchLoader::new()
            .parse_reader(Cursor::new(input), "bom.jsonl")
            .unwrap();
        assert_eq!(batch.ids().collect::<Vec<_>>(), vec!["T-01", "T-02"]);
    }

    #[test]
    fn accepts_bom_with_crlf_line_endings() {
        let input = "\u{feff}{\"id\":\"T-01\",\"p\":\"a\"}\r\n{\"id\":\"T-02\",\"p\":\"b\"}\r\n";
        let batch = JsonlBatchLoader::new()
            .parse_reader(Cursor::new(input), "crlf.jsonl")
            .unwrap();
        assert_eq!(batch.len(), 2);
        assert_eq!(
            batch.get("T-01").unwrap().field("p"),
            Some(&Value::from("a"))
        );
    }

    #[test]
    fn treats_bom_only_and_blank_lines_as_empty() {
        let batch = JsonlBatchLoader::new()
            .parse_reader(Cursor::new("\u{feff}\n\n  \n"), "empty.jsonl")
            .unwrap();
        assert!(batch.is_empty());
    }

    #[test]
    fn reports_invalid_utf8_with_line_number() {
        let input: &[u8] = b"{\"id\":\"T-01\"}\n\n{\"id\":\"T-0\xff\"}\n";
        let err = JsonlBatchLoader::new()
            .parse_reader(Cursor::new(input), "bad.jsonl")
            .unwrap_err();
        assert_eq!(err.to_string(), "bad.jsonl:3: invalid JSON: invalid UTF-8");
        assert!(matches!(err, DiffError::InvalidJson { line: 3, .. }));
    }
}
