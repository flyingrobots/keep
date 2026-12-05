//! This module owns the exception ratchet: the hand-written ceiling and the
//! law that holds a register of architectural exceptions to it.
//!
//! The count may fall and may not rise. The ceiling is a literal, never
//! derived from the register, so a register that gains an entry fails until
//! the ceiling is raised in the same reviewed change, and a register that
//! loses one fails until the ceiling is lowered, so no slack is left for a
//! later entry to use. Every entry is then held to its record law, which
//! requires the approving decision record to be a file the repository
//! holds. The law checks that the record exists; that the record is
//! accepted, and that it approves this exception, remains a review
//! obligation.

use std::collections::BTreeSet;
use std::fmt;

use super::architectural_exception::{
    ArchitecturalException, ExceptionRecordError, ExceptionScope, is_decision_record_path, quoted,
};
use super::source_inventory::InspectionPath;

/// The number of entries the committed register holds, written by hand.
///
/// Raising it needs an approved decision record that each added entry
/// names. The target is zero.
pub(super) const EXCEPTION_CEILING: usize = 0;

/// A register the ratchet refuses.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExceptionRatchetError {
    /// The register lists more entries than its ceiling admits.
    CeilingExceeded {
        /// The hand-written ceiling.
        ceiling: usize,
        /// The entries the register lists.
        listed: usize,
    },
    /// The register lost entries and its ceiling was left above it.
    CeilingNotLowered {
        /// The hand-written ceiling.
        ceiling: usize,
        /// The entries the register lists.
        listed: usize,
    },
    /// An entry fails the record law.
    Record(ExceptionRecordError),
    /// Two neighbouring entries are not in strictly ascending scope order,
    /// which also refuses one scope listed twice.
    OutOfOrder {
        /// The entry listed first.
        earlier: ExceptionScope,
        /// The entry listed directly after it.
        later: ExceptionScope,
    },
}

/// Holds `register` to `ceiling`, each entry to its record law, and the
/// entries to strictly ascending scope order.
///
/// `present` is the set of repository-relative paths the repository holds,
/// which is where an approving decision record must be found.
pub(super) fn hold(
    register: &[ArchitecturalException],
    ceiling: usize,
    present: &BTreeSet<String>,
) -> Result<(), ExceptionRatchetError> {
    let listed = register.len();
    if listed > ceiling {
        return Err(ExceptionRatchetError::CeilingExceeded { ceiling, listed });
    }
    if listed < ceiling {
        return Err(ExceptionRatchetError::CeilingNotLowered { ceiling, listed });
    }
    for exception in register {
        exception
            .admit(present)
            .map_err(ExceptionRatchetError::Record)?;
    }
    register
        .iter()
        .zip(register.iter().skip(1))
        .find(|(earlier, later)| earlier.scope >= later.scope)
        .map_or(Ok(()), |(earlier, later)| {
            Err(ExceptionRatchetError::OutOfOrder {
                earlier: earlier.scope,
                later: later.scope,
            })
        })
}

/// The decision records among the inventoried repository paths.
pub(super) fn decision_records(inventoried: &[InspectionPath]) -> BTreeSet<String> {
    inventoried
        .iter()
        .filter_map(|path| path.as_path().to_str())
        .filter(|path| is_decision_record_path(path))
        .map(str::to_owned)
        .collect()
}

impl fmt::Display for ExceptionRatchetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CeilingExceeded { ceiling, listed } => write!(
                formatter,
                "architectural exception count is {listed}, above its ceiling of {ceiling}; \
                 the count may not rise without an approved decision record and a ceiling \
                 raised by hand in the same change"
            ),
            Self::CeilingNotLowered { ceiling, listed } => write!(
                formatter,
                "architectural exception count is {listed}, below its ceiling of {ceiling}; \
                 lower the ceiling to {listed} in the same change"
            ),
            Self::Record(error) => write!(formatter, "{error}"),
            Self::OutOfOrder { earlier, later } => {
                formatter.write_str(
                    "architectural exception register is not strictly sorted by file and name: ",
                )?;
                quoted(formatter, "", earlier.name)?;
                quoted(formatter, " in ", earlier.file)?;
                quoted(formatter, " is listed directly before ", later.name)?;
                quoted(formatter, " in ", later.file)
            }
        }
    }
}

impl std::error::Error for ExceptionRatchetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Record(error) => Some(error),
            Self::CeilingExceeded { .. }
            | Self::CeilingNotLowered { .. }
            | Self::OutOfOrder { .. } => None,
        }
    }
}

#[cfg(test)]
#[path = "exception_ratchet_tests.rs"]
mod tests;
