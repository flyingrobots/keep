//! This module owns the zoo manifest: one admitted row per fixture.
//!
//! The manifest is a repository format, `keep.architecture-zoo/v1`, defined
//! in the corpus README. Admission refuses anything the README does not
//! define, so a row cannot carry a word no reader would understand.

use std::collections::BTreeSet;

use super::manifest_word::{Category, Outcome, Truth, admitted};

/// The first line of the manifest.
pub(crate) const MANIFEST_VERSION: &str = "keep.architecture-zoo/v1";
/// The second line of the manifest: its fixed columns, in order.
const COLUMNS: [&str; 10] = [
    "fixture",
    "category",
    "truth",
    "reached_from",
    "adapter_item",
    "files",
    "resolver",
    "name_set",
    "crate_boundary",
    "statement",
];
/// The field that says a column does not apply to its row.
const INAPPLICABLE: &str = "-";

/// One fixture: what it does, and what each mechanism did with it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ZooRow {
    pub(crate) fixture: String,
    pub(crate) category: Category,
    pub(crate) truth: Truth,
    /// The files in which a governed module reaches the adapter item; empty
    /// unless the truth is a violation.
    pub(crate) reached_from: BTreeSet<String>,
    pub(crate) files: BTreeSet<String>,
    pub(crate) resolver: Outcome,
    pub(crate) name_set: Outcome,
    pub(crate) crate_boundary: Outcome,
}

/// Why the manifest was refused, with the one-based line that caused it.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct ManifestError {
    pub(crate) line: usize,
    pub(crate) refusal: ManifestRefusal,
}

impl std::fmt::Display for ManifestError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "zoo manifest line {}: {:?}",
            self.line, self.refusal
        )
    }
}

impl std::error::Error for ManifestError {}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ManifestRefusal {
    /// The text does not end in exactly one line feed.
    FinalLineFeed,
    Version {
        observed: String,
    },
    Columns,
    FieldCount {
        observed: usize,
    },
    EmptyField {
        column: &'static str,
    },
    UnknownWord {
        column: &'static str,
        word: String,
    },
    /// A list field is not strictly ascending, so it has two spellings.
    UnsortedList {
        column: &'static str,
    },
    DuplicateFixture,
    /// Only a violation is reached from somewhere, and it always is.
    ReachedFromDisagreesWithTruth,
    /// Only a violation reaches an adapter item, and it always names it.
    AdapterItemDisagreesWithTruth,
    ReachedFromOutsideFiles,
    OutcomeInvalidForTruth {
        column: &'static str,
        outcome: Outcome,
        truth: Truth,
    },
}

/// Admits the manifest text, or refuses it at its first undefined line.
pub(crate) fn parse(text: &str) -> Result<Vec<ZooRow>, ManifestError> {
    let refused = |line, refusal| ManifestError { line, refusal };
    let body = text
        .strip_suffix('\n')
        .filter(|body| !body.ends_with('\n'))
        .ok_or_else(|| refused(0, ManifestRefusal::FinalLineFeed))?;
    let mut lines = body.split('\n').zip(1_usize..);
    let version = lines.next().map_or("", |(line, _)| line);
    if version != MANIFEST_VERSION {
        let observed = version.to_owned();
        return Err(refused(1, ManifestRefusal::Version { observed }));
    }
    if lines.next().map(|(line, _)| line) != Some(COLUMNS.join("\t").as_str()) {
        return Err(refused(2, ManifestRefusal::Columns));
    }
    let mut rows: Vec<ZooRow> = Vec::new();
    for (line, number) in lines {
        let row = row(line).map_err(|refusal| refused(number, refusal))?;
        if rows.iter().any(|earlier| earlier.fixture == row.fixture) {
            return Err(refused(number, ManifestRefusal::DuplicateFixture));
        }
        rows.push(row);
    }
    Ok(rows)
}

fn row(line: &str) -> Result<ZooRow, ManifestRefusal> {
    let fields: Vec<&str> = line.split('\t').collect();
    let Ok(fields) = <[&str; 10]>::try_from(fields.as_slice()) else {
        let observed = fields.len();
        return Err(ManifestRefusal::FieldCount { observed });
    };
    if let Some((column, _)) = COLUMNS
        .iter()
        .zip(fields)
        .find(|(_, field)| field.is_empty())
    {
        return Err(ManifestRefusal::EmptyField { column });
    }
    let [
        fixture,
        category,
        truth,
        reached,
        item,
        files,
        resolver,
        name_set,
        boundary,
        _,
    ] = fields;
    let truth = word("truth", &Truth::WORDS, truth)?;
    let row = ZooRow {
        fixture: fixture.to_owned(),
        category: word("category", &Category::WORDS, category)?,
        truth,
        reached_from: list("reached_from", reached)?,
        files: list("files", files)?,
        resolver: outcome("resolver", resolver, truth)?,
        name_set: outcome("name_set", name_set, truth)?,
        crate_boundary: outcome("crate_boundary", boundary, truth)?,
    };
    consistent(&row, item).map(|()| row)
}

/// Holds the fields of one row to each other.
fn consistent(row: &ZooRow, adapter_item: &str) -> Result<(), ManifestRefusal> {
    let violation = row.truth == Truth::Violation;
    if row.reached_from.is_empty() == violation {
        return Err(ManifestRefusal::ReachedFromDisagreesWithTruth);
    }
    if (adapter_item == INAPPLICABLE) == violation {
        return Err(ManifestRefusal::AdapterItemDisagreesWithTruth);
    }
    if !row.reached_from.is_subset(&row.files) {
        return Err(ManifestRefusal::ReachedFromOutsideFiles);
    }
    Ok(())
}

fn word<T: Copy>(
    column: &'static str,
    words: &[(T, &str)],
    written: &str,
) -> Result<T, ManifestRefusal> {
    admitted(words, written).ok_or_else(|| ManifestRefusal::UnknownWord {
        column,
        word: written.to_owned(),
    })
}

fn outcome(column: &'static str, written: &str, truth: Truth) -> Result<Outcome, ManifestRefusal> {
    let outcome = word(column, &Outcome::WORDS, written)?;
    if outcome.is_defined_for(truth) {
        Ok(outcome)
    } else {
        Err(ManifestRefusal::OutcomeInvalidForTruth {
            column,
            outcome,
            truth,
        })
    }
}

/// A space-separated list in strictly ascending order, or `-` for none.
fn list(column: &'static str, written: &str) -> Result<BTreeSet<String>, ManifestRefusal> {
    if written == INAPPLICABLE {
        return Ok(BTreeSet::new());
    }
    let entries: Vec<&str> = written.split(' ').collect();
    if !entries.is_sorted_by(|earlier, later| earlier < later) {
        return Err(ManifestRefusal::UnsortedList { column });
    }
    Ok(entries.into_iter().map(str::to_owned).collect())
}
