use std::fs::File;
use std::io::{BufRead, BufReader};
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
            let raw_line = line_result.map_err(|source| DiffError::Io {
                path: PathBuf::from(source_name),
                source,
            })?;

            if raw_line.trim().is_empty() {
                continue;
            }

            let record = Record::from_json_line(&raw_line, source_name, line_number)?;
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
}
