//! This module owns the comparison of emitted bytes with expected bytes,
//! reported without carrying either content.

use std::fmt;

/// Where emitted bytes stopped agreeing with the expected bytes.
///
/// The difference carries positions and counts only, never content, so a
/// violation can be logged without disclosing what the store holds. The
/// counts are in-memory byte counts of the compared slices.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ContentDifference {
    expected_length: usize,
    observed_length: usize,
    first_difference: usize,
}

impl ContentDifference {
    /// Compares `observed` with `expected`; `None` means they are equal.
    #[allow(
        dead_code,
        reason = "the laws are stubs in this commit; the next one calls this"
    )]
    pub(super) fn between(expected: &[u8], observed: &[u8]) -> Option<Self> {
        if expected == observed {
            return None;
        }
        let agreeing = expected
            .iter()
            .zip(observed)
            .take_while(|(expected_byte, observed_byte)| expected_byte == observed_byte)
            .count();
        Some(Self {
            expected_length: expected.len(),
            observed_length: observed.len(),
            first_difference: agreeing,
        })
    }

    /// Returns how many bytes the law expected.
    #[must_use]
    pub const fn expected_length(self) -> usize {
        self.expected_length
    }

    /// Returns how many bytes the adapter emitted.
    #[must_use]
    pub const fn observed_length(self) -> usize {
        self.observed_length
    }

    /// Returns the first position, counted from the start of the compared
    /// bytes, at which the two disagree.
    ///
    /// When one is a strict prefix of the other, this is the length of the
    /// shorter one.
    #[must_use]
    pub const fn first_difference(self) -> usize {
        self.first_difference
    }
}

impl fmt::Display for ContentDifference {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "expected {} bytes, observed {} bytes, first difference at position {}",
            self.expected_length, self.observed_length, self.first_difference
        )
    }
}
