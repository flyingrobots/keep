//! This module owns the projections the conformance laws assert on: what a
//! law call reported, and the fixtures every adapter is given.

use keep::conformance::read_laws::{
    ContentDifference, ReadLaw, ReadLawObservation, ReadLawViolation,
};
use keep::{ByteLength, ByteOffset, ByteRange, ByteRangeError, ContentReads};

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

/// What one law call reported: the broken law and its observation, or `None`
/// when the law passed.
pub(super) type Reported<C> = Option<(ReadLaw, ReadLawObservation<C>)>;

/// The law a call reported broken and the observation that broke it, or
/// `None` when the law passed.
pub(super) fn reported<C: ContentReads>(outcome: Result<(), ReadLawViolation<C>>) -> Reported<C> {
    outcome
        .err()
        .map(|violation| (violation.law(), violation.into_observation()))
}

/// The expected length, the observed length and the first differing
/// position of one content difference.
pub(super) const fn shape(difference: &ContentDifference) -> (usize, usize, usize) {
    (
        difference.expected_length(),
        difference.observed_length(),
        difference.first_difference(),
    )
}

/// The range of `length` bytes at `offset`.
pub(super) const fn range(offset: u64, length: u64) -> Result<ByteRange, ByteRangeError> {
    ByteRange::new(ByteOffset::new(offset), ByteLength::new(length))
}

/// Deterministic content of `length` bytes that crosses chunk boundaries
/// when it is long enough (xorshift64, fixed seed).
pub(super) fn generated_content(length: usize) -> Vec<u8> {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect()
}
