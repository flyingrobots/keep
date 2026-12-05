//! This module owns the bytes one operation's output accepted: compared
//! exactly, and printed as a length and a short prefix so a report never
//! carries a whole blob.

use std::fmt;

/// How many leading bytes of an output a report prints.
const PRINTED_BYTES: usize = 8;

/// Every byte one operation's output accepted, compared exactly.
#[derive(Clone, Eq, PartialEq)]
pub(super) struct AcceptedBytes(Vec<u8>);

impl AcceptedBytes {
    /// Wraps the bytes a sink accepted.
    pub(super) const fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// The exact bytes.
    pub(super) fn as_slice(&self) -> &[u8] {
        &self.0
    }

    /// The first offset at which the two outputs differ, counting a missing
    /// byte as a difference.
    pub(super) fn first_difference(&self, other: &Self) -> Option<usize> {
        let shared = self
            .0
            .iter()
            .zip(&other.0)
            .position(|(left, right)| left != right);
        shared.or_else(|| (self.0.len() != other.0.len()).then(|| self.0.len().min(other.0.len())))
    }
}

/// Prints the length and a short prefix, never a whole blob.
impl fmt::Debug for AcceptedBytes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let prefix = self.0.get(..PRINTED_BYTES).unwrap_or(&self.0);
        write!(formatter, "{} bytes starting {prefix:02x?}", self.0.len())
    }
}
