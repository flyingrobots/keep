//! This module owns the version of the published read-law suite.

use std::fmt;

/// The version of the read-law suite.
///
/// Each law family under `keep::conformance` carries its own suite version;
/// this one belongs to the read laws alone.
///
/// A statement that an adapter passed the read laws is meaningful only
/// together with this version. The number changes whenever a law is added,
/// removed, or changed in what it accepts, so "passed suite version 1" keeps
/// one meaning.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ReadLawSuiteVersion(u32);

impl ReadLawSuiteVersion {
    pub(super) const CURRENT: Self = Self(1);

    /// Returns the version number.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for ReadLawSuiteVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}
