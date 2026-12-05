//! This module owns how a failed law prints its error.
//!
//! The test runner prints a returned error with `Debug`, which escapes the line
//! breaks of `hdiutil`'s and `lsof`'s reports. This wrapper prints `Display`.

use std::{error::Error, fmt};

/// A law's failure, printed by the test runner as the error's `Display`.
pub(super) struct DisplayedFailure(Box<dyn Error>);

impl fmt::Debug for DisplayedFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl<Failure: Into<Box<dyn Error>>> From<Failure> for DisplayedFailure {
    fn from(failure: Failure) -> Self {
        Self(failure.into())
    }
}

/// What a law in this binary returns.
pub(super) type LawResult = Result<(), DisplayedFailure>;
