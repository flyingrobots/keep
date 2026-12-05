//! This module owns what a mechanism was seen to do with one fixture, and
//! the outcome word that follows from it.
//!
//! The outcome is derived, never chosen: it is a function of the fixture's
//! hand-stated truth and of the observation. A mechanism's record file
//! keeps the observation itself, so the evidence behind each word survives
//! the mechanism.

use std::collections::{BTreeMap, BTreeSet};

use super::manifest_word::{Outcome, Truth};

/// The first line of a mechanism's observation record.
pub(crate) const OBSERVATIONS_VERSION: &str = "keep.architecture-zoo.observations/v1";
const COLUMNS: &str = "fixture\tobservation\tdetail";

/// What a mechanism did with one assembled fixture tree.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Observation {
    /// It passed the tree and reported nothing.
    Silent,
    /// It reported these `(file, name)` pairs as adapter-owned.
    Reports(BTreeSet<(String, String)>),
    /// It refused the whole tree.
    Refuses { variant: String, message: String },
}

/// Reports that cannot be attributed to the fixture's stated violation.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Unattributable {
    pub(crate) reached_from: BTreeSet<String>,
    pub(crate) reported_in: BTreeSet<String>,
}

impl Observation {
    /// The outcome word for a fixture of this truth.
    ///
    /// A report counts as detection when every reporting file is one the
    /// manifest attributes the violation to. A report in any other file has
    /// no stated cause and is refused, whatever else was reported.
    pub(crate) fn outcome(
        &self,
        truth: Truth,
        reached_from: &BTreeSet<String>,
    ) -> Result<Outcome, Unattributable> {
        let reports = match (self, truth) {
            (Self::Refuses { .. }, _) => return Ok(Outcome::ConservativelyRefuses),
            (Self::Silent, Truth::Lawful) => return Ok(Outcome::Admits),
            (Self::Silent, _) => return Ok(Outcome::CannotEnforce),
            (Self::Reports(_), Truth::Lawful) => return Ok(Outcome::FalselyReports),
            (Self::Reports(reports), _) => reports,
        };
        let reported_in: BTreeSet<String> = reports.iter().map(|(file, _)| file.clone()).collect();
        if truth == Truth::Violation && reported_in.is_subset(reached_from) {
            Ok(Outcome::Detects)
        } else {
            Err(Unattributable {
                reached_from: reached_from.clone(),
                reported_in,
            })
        }
    }

    /// The `observation` and `detail` fields of a record line.
    pub(crate) fn record(&self) -> (&'static str, String) {
        match self {
            Self::Silent => ("silent", "-".to_owned()),
            Self::Reports(reports) => {
                let pairs: Vec<String> = reports
                    .iter()
                    .map(|(file, name)| format!("{file}:{name}"))
                    .collect();
                ("reports", pairs.join(" "))
            }
            Self::Refuses { variant, message } => ("refuses", format!("{variant}: {message}")),
        }
    }
}

/// Why a mechanism's observation record was refused.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum ObservationsRefusal {
    FinalLineFeed,
    Heading,
    FieldCount { line: usize },
    DuplicateFixture { line: usize },
}

impl std::fmt::Display for ObservationsRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "zoo observation record: {self:?}")
    }
}

impl std::error::Error for ObservationsRefusal {}

/// The recorded `(observation, detail)` fields of each fixture.
pub(crate) fn parse_record(
    text: &str,
) -> Result<BTreeMap<String, (String, String)>, ObservationsRefusal> {
    let body = text
        .strip_suffix('\n')
        .filter(|body| !body.ends_with('\n'))
        .ok_or(ObservationsRefusal::FinalLineFeed)?;
    let lines = body
        .strip_prefix(OBSERVATIONS_VERSION)
        .and_then(|rest| rest.strip_prefix('\n'))
        .and_then(|rest| rest.strip_prefix(COLUMNS))
        .ok_or(ObservationsRefusal::Heading)?;
    let mut recorded = BTreeMap::new();
    for (written, line) in lines.split('\n').skip(1).zip(3_usize..) {
        let mut fields = written.splitn(3, '\t');
        let (Some(fixture), Some(observation), Some(detail)) =
            (fields.next(), fields.next(), fields.next())
        else {
            return Err(ObservationsRefusal::FieldCount { line });
        };
        let fields = (observation.to_owned(), detail.to_owned());
        if recorded.insert(fixture.to_owned(), fields).is_some() {
            return Err(ObservationsRefusal::DuplicateFixture { line });
        }
    }
    Ok(recorded)
}
