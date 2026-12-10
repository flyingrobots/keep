//! This module owns the defects of a caller's fixture that stop a read law
//! before it can judge the adapter.

use std::fmt;

use crate::ByteRange;

/// Why a law could not judge the adapter with the fixture it was given.
///
/// A fixture defect is a fault in the caller's arguments, not in the
/// adapter. The law refuses instead of passing, so a law never passes
/// without having checked what its name says.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadLawFixtureDefect {
    /// The range law was given no ranges, so no in-bounds read would be
    /// checked.
    NoRanges,
    /// A requested range does not lie inside the expected content, so the
    /// law has no expected bytes to compare with.
    #[non_exhaustive]
    RangeOutsideContent {
        /// The range the fixture asked for.
        requested: ByteRange,
        /// The in-memory length of the expected content.
        content_length: usize,
    },
    /// The expected content is so long that the one-byte range just past
    /// its end cannot be represented.
    #[non_exhaustive]
    PastEndProbeUnrepresentable {
        /// The in-memory length of the expected content.
        content_length: usize,
    },
}

impl fmt::Display for ReadLawFixtureDefect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRanges => formatter.write_str("the fixture names no range to read"),
            Self::RangeOutsideContent {
                requested,
                content_length,
            } => write!(
                formatter,
                "the fixture range at offset {} of length {} is outside the {content_length} \
                 expected bytes",
                requested.offset(),
                requested.length()
            ),
            Self::PastEndProbeUnrepresentable { content_length } => write!(
                formatter,
                "no one-byte range past {content_length} expected bytes is representable"
            ),
        }
    }
}
