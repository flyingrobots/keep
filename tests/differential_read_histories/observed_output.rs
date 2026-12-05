//! This module owns what one operation did to its caller's output: every
//! byte the output accepted, compared exactly, and how many times the output
//! was flushed.
//!
//! Both adapters document that a read does not flush the caller's writer, so
//! the flush count is contractual and compared. A report prints the length
//! and a short prefix, never a whole blob.

use std::fmt;

/// How many leading bytes of an output a report prints.
const PRINTED_BYTES: usize = 8;

/// The bytes one operation's output accepted and its flush count.
#[derive(Clone, Eq, PartialEq)]
pub(super) struct ObservedOutput {
    accepted: Vec<u8>,
    flushes: usize,
}

impl ObservedOutput {
    /// What a sink accepted and how often it was flushed.
    pub(super) const fn new(accepted: Vec<u8>, flushes: usize) -> Self {
        Self { accepted, flushes }
    }

    /// The exact accepted bytes.
    pub(super) fn as_slice(&self) -> &[u8] {
        &self.accepted
    }

    /// How many times the operation flushed the output.
    pub(super) const fn flushes(&self) -> usize {
        self.flushes
    }

    /// The first offset at which the two outputs differ, counting a missing
    /// byte as a difference.
    pub(super) fn first_difference(&self, other: &Self) -> Option<usize> {
        let (ours, theirs) = (&self.accepted, &other.accepted);
        let shared = ours
            .iter()
            .zip(theirs)
            .position(|(left, right)| left != right);
        shared.or_else(|| (ours.len() != theirs.len()).then(|| ours.len().min(theirs.len())))
    }
}

/// Prints the length, a short prefix and the flush count.
impl fmt::Debug for ObservedOutput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let prefix = self.accepted.get(..PRINTED_BYTES).unwrap_or(&self.accepted);
        write!(
            formatter,
            "{} bytes starting {prefix:02x?}, flushed {} times",
            self.accepted.len(),
            self.flushes
        )
    }
}
