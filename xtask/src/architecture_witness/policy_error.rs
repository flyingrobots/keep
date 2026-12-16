//! This module owns the typed refusals of policy construction.

use std::error::Error;
use std::fmt;

use super::witness_error::WitnessError;

/// A refusal to construct an architecture policy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PolicyError {
    /// A field's value is refused by the record's validation.
    Invalid(WitnessError),
    /// The governed-module list names one module twice.
    GovernedModuleRepeated {
        /// The repeated module.
        module: String,
    },
    /// The register holds more entries than its ceiling admits.
    ExceptionCeilingExceeded {
        /// The largest admitted number of entries.
        ceiling: u32,
        /// The number of entries in the register.
        observed: usize,
    },
    /// A length or count does not fit the preimage's 32-bit prefix.
    PreimageLength {
        /// The length or count that does not fit.
        observed: usize,
    },
}

impl fmt::Display for PolicyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(source) => write!(formatter, "policy is refused: {source}"),
            other => write!(formatter, "policy is refused: {other:?}"),
        }
    }
}

impl Error for PolicyError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Invalid(source) => Some(source),
            _ => None,
        }
    }
}

impl From<WitnessError> for PolicyError {
    fn from(source: WitnessError) -> Self {
        Self::Invalid(source)
    }
}
