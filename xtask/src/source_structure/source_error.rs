//! This module owns typed source-structure failures and stable diagnostics.

use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::string::FromUtf8Error;

use crate::diagnostic::{escaped_controls, escaped_path};
use crate::git_inventory::GitInventoryError;

use super::decision_record::DecisionRecordError;
use super::exception_ratchet::ExceptionRatchetError;
use super::import_direction::ImportDirectionError;

pub(crate) enum SourceStructureError {
    /// Git's tracked file mode disagrees with the opened worktree object.
    ExecutionModeChanged {
        /// Ambient display path for the disagreed repository entry.
        path: PathBuf,
        /// Canonical tracked mode label admitted from the index.
        tracked: &'static str,
        /// Canonical mode label observed from the opened worktree object.
        worktree: &'static str,
    },
    /// A decision record cannot be admitted as bounded UTF-8 text.
    DecisionRecord(DecisionRecordError),
    /// The architectural exception register fails its ceiling or a record law.
    ExceptionRatchet(ExceptionRatchetError),
    GitInventory(GitInventoryError),
    /// A core or port module names an adapter-owned item, or cannot be read.
    ImportDirection(ImportDirectionError),
    /// `git ls-files --stage` returned a malformed, unmerged, or duplicate record.
    GitIndexRecord,
    GitPathEncoding {
        operation: &'static str,
        source: FromUtf8Error,
    },
    Inspect {
        path: PathBuf,
        source: io::Error,
    },
    InvalidPath(String),
    NonRegular(PathBuf),
    PythonSource(PathBuf),
    ForbiddenFilename(PathBuf),
    RepositoryRootChanged(PathBuf),
    SourceFileChanged(PathBuf),
    Violations {
        maximum: u64,
        paths: Vec<PathBuf>,
    },
}

impl fmt::Debug for SourceStructureError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

impl fmt::Display for SourceStructureError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExecutionModeChanged {
                path,
                tracked,
                worktree,
            } => {
                formatter.write_str("repository execution mode differs from the index for `")?;
                escaped_path(formatter, path)?;
                write!(
                    formatter,
                    "`: tracked mode is {tracked}, worktree mode is {worktree}"
                )
            }
            Self::DecisionRecord(error) => write!(formatter, "{error}"),
            Self::ExceptionRatchet(error) => write!(formatter, "{error}"),
            Self::GitInventory(error) => write!(formatter, "{error}"),
            Self::ImportDirection(error) => write!(formatter, "{error}"),
            Self::GitIndexRecord => {
                formatter.write_str("git returned an invalid tracked file-mode record")
            }
            Self::GitPathEncoding { operation, .. } => {
                write!(formatter, "`{operation}` returned a non-UTF-8 path")
            }
            Self::Inspect { path, .. } => {
                formatter.write_str("cannot inspect `")?;
                escaped_path(formatter, path)?;
                formatter.write_str("`")
            }
            Self::InvalidPath(path) => {
                formatter.write_str("git returned unsafe path `")?;
                escaped_controls(formatter, path)?;
                formatter.write_str("`")
            }
            Self::NonRegular(path) => {
                formatter.write_str("repository source module is not a regular file: `")?;
                escaped_path(formatter, path)?;
                formatter.write_str("`")
            }
            Self::PythonSource(path) => {
                formatter.write_str("pure Rust source boundary refuses Python module `")?;
                escaped_path(formatter, path)?;
                formatter.write_str("`")
            }
            Self::ForbiddenFilename(path) => {
                formatter.write_str("repository source uses forbidden filename `")?;
                escaped_path(formatter, path)?;
                formatter.write_str("`")
            }
            Self::RepositoryRootChanged(path) => {
                formatter.write_str("repository root changed during source inspection: `")?;
                escaped_path(formatter, path)?;
                formatter.write_str("`")
            }
            Self::SourceFileChanged(path) => {
                formatter.write_str("repository source changed during inspection: `")?;
                escaped_path(formatter, path)?;
                formatter.write_str("`")
            }
            Self::Violations { maximum, paths } => violations_display(formatter, *maximum, paths),
        }
    }
}

impl Error for SourceStructureError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::DecisionRecord(error) => Some(error),
            Self::ExceptionRatchet(error) => Some(error),
            Self::GitInventory(error) => Some(error),
            Self::ImportDirection(error) => Some(error),
            Self::GitPathEncoding { source, .. } => Some(source),
            Self::Inspect { source, .. } => Some(source),
            Self::ExecutionModeChanged { .. }
            | Self::GitIndexRecord
            | Self::InvalidPath(_)
            | Self::NonRegular(_)
            | Self::PythonSource(_)
            | Self::ForbiddenFilename(_)
            | Self::RepositoryRootChanged(_)
            | Self::SourceFileChanged(_)
            | Self::Violations { .. } => None,
        }
    }
}

impl From<GitInventoryError> for SourceStructureError {
    fn from(error: GitInventoryError) -> Self {
        Self::GitInventory(error)
    }
}

impl From<DecisionRecordError> for SourceStructureError {
    fn from(error: DecisionRecordError) -> Self {
        Self::DecisionRecord(error)
    }
}

impl From<ExceptionRatchetError> for SourceStructureError {
    fn from(error: ExceptionRatchetError) -> Self {
        Self::ExceptionRatchet(error)
    }
}

impl From<ImportDirectionError> for SourceStructureError {
    fn from(error: ImportDirectionError) -> Self {
        Self::ImportDirection(error)
    }
}

fn violations_display(
    formatter: &mut fmt::Formatter<'_>,
    maximum: u64,
    paths: &[PathBuf],
) -> fmt::Result {
    write!(
        formatter,
        "repository source modules exceed the {maximum}-line hard maximum"
    )?;
    for path in paths {
        formatter.write_str("; ")?;
        escaped_path(formatter, path)?;
        write!(formatter, ": >{maximum}")?;
    }
    Ok(())
}
