use std::error::Error;
use std::fmt;
use std::path::PathBuf;
use std::process::ExitCode;

use crate::formatter::escape_control;

#[derive(Debug)]
pub enum DiffError {
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    InvalidJson {
        source_name: String,
        line: usize,
        message: String,
    },
    NonObjectRecord {
        source_name: String,
        line: usize,
    },
    MissingId {
        source_name: String,
        line: usize,
    },
    InvalidId {
        source_name: String,
        line: usize,
    },
    DuplicateId {
        source_name: String,
        line: usize,
        id: String,
    },
    Usage(String),
}

impl DiffError {
    pub fn exit_code(&self) -> ExitCode {
        match self {
            Self::Io { .. } => ExitCode::from(1),
            Self::InvalidJson { .. }
            | Self::NonObjectRecord { .. }
            | Self::MissingId { .. }
            | Self::InvalidId { .. }
            | Self::DuplicateId { .. }
            | Self::Usage(_) => ExitCode::from(2),
        }
    }
}

impl fmt::Display for DiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(f, "failed to read '{}': {source}", path.display())
            }
            Self::InvalidJson {
                source_name,
                line,
                message,
            } => write!(f, "{source_name}:{line}: invalid JSON: {message}"),
            Self::NonObjectRecord { source_name, line } => {
                write!(f, "{source_name}:{line}: each line must be a JSON object")
            }
            Self::MissingId { source_name, line } => {
                write!(f, "{source_name}:{line}: missing 'id' field")
            }
            Self::InvalidId { source_name, line } => {
                write!(
                    f,
                    "{source_name}:{line}: 'id' field must be a non-empty string"
                )
            }
            Self::DuplicateId {
                source_name,
                line,
                id,
            } => write!(
                f,
                "{source_name}:{line}: duplicate id '{}'",
                escape_control(id)
            ),
            Self::Usage(message) => write!(f, "{message}"),
        }
    }
}

impl Error for DiffError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::InvalidJson { .. }
            | Self::NonObjectRecord { .. }
            | Self::MissingId { .. }
            | Self::InvalidId { .. }
            | Self::DuplicateId { .. }
            | Self::Usage(_) => None,
        }
    }
}
