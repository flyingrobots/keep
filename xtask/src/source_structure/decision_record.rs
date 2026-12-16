//! This module owns decision records as the exception laws read them: which
//! inventoried paths are numbered records, their bounded text, and whether
//! a record names the scope of an exception.
//!
//! A record names a scope when one line of its text holds the file path in
//! backticks and the item name in backticks, each exactly as the entry
//! writes it. The pair is what is bound: a file named on one line and a name
//! on another is not a pairing the record made.
//! That is a textual binding and nothing more: it shows that a numbered
//! record in the repository was written, or edited, to mention this file
//! and this name. It does not show that a person accepted the record.

use std::collections::BTreeMap;
use std::fmt;
use std::io::Read;

use crate::diagnostic::escaped_controls;
use crate::repository_file::RepositoryRoot;

use super::architectural_exception::ExceptionScope;
use super::source_error::SourceStructureError;
use super::source_inventory::InspectionPath;

/// The directory that holds numbered decision records.
const DECISION_RECORD_DIRECTORY: &str = "docs/adr/";
/// The digits that begin a decision record's file name.
const DECISION_RECORD_NUMBER_DIGITS: usize = 4;
/// Records are held in memory while the register is checked.
const DECISION_RECORD_BYTE_LIMIT: u64 = 1 << 20;

/// The text of every numbered decision record the repository holds, by
/// repository-relative path.
#[derive(Debug, Default, Eq, PartialEq)]
pub(crate) struct DecisionRecords {
    texts: BTreeMap<String, String>,
}

/// What a record says about one scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ScopeMention {
    /// The repository holds no record at the path.
    RecordMissing,
    /// The record does not hold the file path in backticks.
    FileOmitted,
    /// The record holds the file path and not the item name in backticks.
    NameOmitted,
    /// The record holds both, and no single line holds both. The file may
    /// be paired with another name there, and the name with another file.
    Split,
    /// One line of the record holds both.
    Named,
}

/// A decision record whose bytes cannot be admitted as text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum DecisionRecordError {
    /// The record exceeds the bound the check reads into memory.
    TooLarge {
        /// Repository-relative path of the record.
        path: String,
        /// The bound, in bytes.
        maximum: u64,
    },
    /// The record is a symbolic link or another object that is not a
    /// regular file.
    NonRegular {
        /// Repository-relative path of the record.
        path: String,
    },
    /// The record is not valid UTF-8.
    Encoding {
        /// Repository-relative path of the record.
        path: String,
    },
}

impl DecisionRecords {
    /// Collects records already admitted as text, by path. Production code
    /// builds the set only by reading the inventory.
    #[cfg(test)]
    pub(super) const fn from_texts(texts: BTreeMap<String, String>) -> Self {
        Self { texts }
    }

    /// Reads every numbered decision record among `inventoried`.
    ///
    /// Fails closed: a record that cannot be opened as a regular file, read,
    /// or admitted as bounded UTF-8 refuses the whole check.
    pub(super) fn read(
        source_root: &RepositoryRoot,
        inventoried: &[InspectionPath],
    ) -> Result<Self, SourceStructureError> {
        let mut texts = BTreeMap::new();
        for (path, relative) in numbered_records(inventoried) {
            let source = super::admit_regular(source_root, relative.as_path(), None)
                .map_err(|error| as_record_refusal(path, error))?;
            let mut bytes = Vec::new();
            source
                .file()
                .take(DECISION_RECORD_BYTE_LIMIT.saturating_add(1))
                .read_to_end(&mut bytes)
                .map_err(|error| SourceStructureError::Inspect {
                    path: source.path().to_owned(),
                    source: error,
                })?;
            source.verify_current(source_root)?;
            texts.insert(path.to_owned(), record_text(path, bytes)?);
        }
        Ok(Self { texts })
    }

    /// What the record at `path` says about `scope`.
    pub(super) fn mention(&self, path: &str, scope: ExceptionScope) -> ScopeMention {
        let Some(text) = self.texts.get(path) else {
            return ScopeMention::RecordMissing;
        };
        let file = format!("`{}`", scope.file);
        let name = format!("`{}`", scope.name);
        if text
            .lines()
            .any(|line| line.contains(&file) && line.contains(&name))
        {
            ScopeMention::Named
        } else if !text.contains(&file) {
            ScopeMention::FileOmitted
        } else if !text.contains(&name) {
            ScopeMention::NameOmitted
        } else {
            ScopeMention::Split
        }
    }
}

/// The numbered decision records among the inventoried repository paths.
pub(super) fn numbered_records(
    inventoried: &[InspectionPath],
) -> impl Iterator<Item = (&str, &InspectionPath)> {
    inventoried
        .iter()
        .filter_map(|relative| relative.as_path().to_str().map(|path| (path, relative)))
        .filter(|(path, _)| is_decision_record_path(path))
}

/// Names a non-regular object at `path` as the decision record it is; any
/// other failure to open it is passed through.
pub(super) fn as_record_refusal(path: &str, error: SourceStructureError) -> SourceStructureError {
    match error {
        SourceStructureError::NonRegular(_) => {
            SourceStructureError::DecisionRecord(DecisionRecordError::NonRegular {
                path: path.to_owned(),
            })
        }
        other => other,
    }
}

/// Admits the bytes read for the record at `path` as bounded UTF-8 text.
pub(super) fn record_text(path: &str, bytes: Vec<u8>) -> Result<String, DecisionRecordError> {
    let path = path.to_owned();
    if u64::try_from(bytes.len()).map_or(true, |length| length > DECISION_RECORD_BYTE_LIMIT) {
        return Err(DecisionRecordError::TooLarge {
            path,
            maximum: DECISION_RECORD_BYTE_LIMIT,
        });
    }
    String::from_utf8(bytes).map_err(|_| DecisionRecordError::Encoding { path })
}

/// Whether `path` could be a numbered decision record, by its form alone.
pub(super) fn is_decision_record_path(path: &str) -> bool {
    path.strip_prefix(DECISION_RECORD_DIRECTORY)
        .and_then(|file| file.strip_suffix(".md"))
        .and_then(|stem| stem.split_once('-'))
        .is_some_and(|(number, slug)| {
            number.len() == DECISION_RECORD_NUMBER_DIGITS
                && number.chars().all(|digit| digit.is_ascii_digit())
                && is_slug(slug)
        })
}

fn is_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        })
}

impl fmt::Display for DecisionRecordError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Self::TooLarge { path, .. } | Self::NonRegular { path } | Self::Encoding { path }) =
            self;
        formatter.write_str("decision record `")?;
        escaped_controls(formatter, path)?;
        match self {
            Self::TooLarge { maximum, .. } => {
                write!(formatter, "` exceeds the {maximum}-byte bound")
            }
            Self::NonRegular { .. } => formatter.write_str("` is not a regular file"),
            Self::Encoding { .. } => formatter.write_str("` is not UTF-8"),
        }
    }
}

impl std::error::Error for DecisionRecordError {}

#[cfg(test)]
#[path = "decision_record_tests.rs"]
mod tests;
