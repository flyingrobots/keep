//! This module owns the exception ratchet: the hand-written ceiling, the
//! law that holds a register of architectural exceptions to it, and the
//! admitted register that law returns.
//!
//! The count may fall and may not rise. The ceiling is a literal, never
//! derived from the register, so a register that gains an entry fails until
//! the ceiling is raised in the same change, and a register that loses one
//! fails until the ceiling is lowered, so no slack is left for a later
//! entry to use. A count alone would let one entry be swapped for another;
//! the record law closes that by requiring each entry's decision record to
//! name the entry's file and name on one line, so a new or changed scope
//! needs an edit under `docs/adr/` unless such a line already exists.
//!
//! [`AdmittedRegister`] can only be built by [`hold`]. A law that consumes
//! exceptions takes that type, so it cannot be handed an unchecked list.
//! The value witnesses the record law, the order law and the ceiling `hold`
//! was given; the one production caller passes [`EXCEPTION_CEILING`].

use std::fmt;

use super::architectural_exception::{ArchitecturalException, ExceptionScope};
use super::decision_record::DecisionRecords;
use super::exception_record_error::{ExceptionRecordError, REGISTER_FILE, quoted};

/// The number of entries the committed register holds, written by hand.
///
/// Raise it only together with an entry whose decision record names that
/// entry's file and name. The target is zero.
pub(super) const EXCEPTION_CEILING: usize = 0;

/// The file that holds the ceiling, repository-relative.
const CEILING_FILE: &str = "xtask/src/source_structure/exception_ratchet.rs";

/// A register that [`hold`] admitted. It has no other constructor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct AdmittedRegister<'register> {
    exceptions: &'register [ArchitecturalException],
}

impl<'register> AdmittedRegister<'register> {
    /// The admitted entries, strictly sorted by file and name.
    pub(super) const fn exceptions(&self) -> &'register [ArchitecturalException] {
        self.exceptions
    }
}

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

/// Holds `register` to `ceiling`, each entry to its record law against
/// `records`, and the entries to strictly ascending scope order.
pub(super) fn hold<'register>(
    register: &'register [ArchitecturalException],
    ceiling: usize,
    records: &DecisionRecords,
) -> Result<AdmittedRegister<'register>, ExceptionRatchetError> {
    let listed = register.len();
    if listed > ceiling {
        return Err(ExceptionRatchetError::CeilingExceeded { ceiling, listed });
    }
    if listed < ceiling {
        return Err(ExceptionRatchetError::CeilingNotLowered { ceiling, listed });
    }
    for exception in register {
        exception
            .admit(records)
            .map_err(ExceptionRatchetError::Record)?;
    }
    let disorder = register
        .iter()
        .zip(register.iter().skip(1))
        .find(|(earlier, later)| earlier.scope >= later.scope);
    match disorder {
        Some((earlier, later)) => Err(ExceptionRatchetError::OutOfOrder {
            earlier: earlier.scope,
            later: later.scope,
        }),
        None => Ok(AdmittedRegister {
            exceptions: register,
        }),
    }
}

impl fmt::Display for ExceptionRatchetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CeilingExceeded { ceiling, listed } => {
                write!(
                    formatter,
                    "architectural exception count is {listed}, above its ceiling of \
                     {ceiling}; remove the added entry from "
                )?;
                quoted(formatter, "", REGISTER_FILE)?;
                formatter.write_str(
                    ", or cite for it a decision record that names its file and name and \
                     raise `EXCEPTION_CEILING` by hand in ",
                )?;
                quoted(formatter, "", CEILING_FILE)
            }
            Self::CeilingNotLowered { ceiling, listed } => {
                write!(
                    formatter,
                    "architectural exception count is {listed}, below its ceiling of \
                     {ceiling}; lower `EXCEPTION_CEILING` to {listed} in "
                )?;
                quoted(formatter, "", CEILING_FILE)
            }
            Self::Record(error) => write!(formatter, "{error}"),
            Self::OutOfOrder { earlier, later } => {
                quoted(formatter, "architectural exception for ", earlier.name)?;
                quoted(formatter, " in ", earlier.file)?;
                quoted(formatter, " is listed directly before ", later.name)?;
                quoted(formatter, " in ", later.file)?;
                formatter.write_str("; sort the entries strictly by file and name in ")?;
                quoted(formatter, "", REGISTER_FILE)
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
