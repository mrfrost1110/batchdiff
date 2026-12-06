pub mod diff;
pub mod error;
pub mod formatter;
pub mod loader;
pub mod record;

use std::path::Path;

pub use diff::{
    BatchComparator, DiffReport, DiffStatus, DiffSummary, FieldChange, FieldFilter, FieldSnapshot,
    RecordComparator, RecordDiff,
};
pub use error::DiffError;
pub use formatter::{MarkdownFormatter, ReportFormatter, TerminalFormatter};
pub use loader::{BatchLoader, JsonlBatchLoader};
pub use record::{Batch, Record};

pub struct DiffApp<L, C, F> {
    loader: L,
    comparator: C,
    formatter: F,
}

impl<L, C, F> DiffApp<L, C, F>
where
    L: BatchLoader,
    C: BatchComparator,
    F: ReportFormatter,
{
    #[must_use]
    pub const fn new(loader: L, comparator: C, formatter: F) -> Self {
        Self {
            loader,
            comparator,
            formatter,
        }
    }

    pub fn run(&self, baseline_path: &Path, candidate_path: &Path) -> Result<String, DiffError> {
        let baseline = self.loader.load(baseline_path)?;
        let candidate = self.loader.load(candidate_path)?;
        let report = self.comparator.compare(&baseline, &candidate);
        Ok(self.formatter.format(&report))
    }
}
