//! This module owns the typed report that one read law was broken.

use std::error::Error;
use std::fmt;

use super::{READ_LAW_SUITE_VERSION, ReadLaw, ReadLawObservation, ReadLawSuiteVersion};
use crate::store::ContentReads;

/// One read law, broken, with the observation that broke it.
///
/// The value is generic over the adapter so that it carries the adapter's
/// own errors and receipts. It implements [`Error`]; `source()` returns the
/// adapter error when the observation carries one.
pub struct ReadLawViolation<C: ContentReads> {
    law: ReadLaw,
    observation: ReadLawObservation<C>,
}

impl<C: ContentReads> ReadLawViolation<C> {
    #[allow(
        dead_code,
        reason = "the laws are stubs in this commit; the next one calls this"
    )]
    pub(super) const fn new(law: ReadLaw, observation: ReadLawObservation<C>) -> Self {
        Self { law, observation }
    }

    /// Returns the law that was broken.
    #[must_use]
    pub const fn law(&self) -> ReadLaw {
        self.law
    }

    /// Returns the observation that broke the law.
    #[must_use]
    pub const fn observation(&self) -> &ReadLawObservation<C> {
        &self.observation
    }

    /// Returns the observation, with the adapter's errors and receipts owned.
    #[must_use]
    pub fn into_observation(self) -> ReadLawObservation<C> {
        self.observation
    }

    /// Returns the version of the suite whose law was broken.
    #[must_use]
    pub const fn suite_version(&self) -> ReadLawSuiteVersion {
        READ_LAW_SUITE_VERSION
    }
}

impl<C: ContentReads> fmt::Debug for ReadLawViolation<C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReadLawViolation")
            .field("law", &self.law)
            .field("observation", &self.observation)
            .finish()
    }
}

impl<C: ContentReads> fmt::Display for ReadLawViolation<C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "read law {} of suite version {} is broken: {}",
            self.law, READ_LAW_SUITE_VERSION, self.observation
        )
    }
}

impl<C: ContentReads> Error for ReadLawViolation<C> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.observation.adapter_error()
    }
}
