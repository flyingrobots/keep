//! Generated entry sequences, outcome classes and counterexample reduction
//! for the incremental-admission differential law.
//!
//! Input classes: zero to [`MAXIMUM_ENTRIES`] entries; lengths mostly lawful,
//! otherwise zero, one, the profile minimum and maximum and one past each,
//! or `u32::MAX`; offsets mostly contiguous, otherwise a gap, an overlap or a
//! jump near `u64::MAX`; a target equal to the sum, empty, one off, or
//! arbitrary; and an entry limit of zero, one, the count minus one, the
//! count, or the protocol maximum. `OffsetOverflow` is unreachable through
//! admission: offsets must start at zero and stay contiguous, and at most
//! 2^20 entries of under 2^32 bytes cannot approach `u64::MAX`.

use super::{
    Outcome, batch_reference, counted_admission, entry, projection, streaming_admission,
    streaming_expectation, target,
};
use crate::{BlobId, LayoutEntry, LayoutEntryLimit, LayoutValidationError};

const MAXIMUM_ENTRIES: u64 = 10;
const LENGTH_CLASSES: [u32; 8] = [0, 1, 16_383, 16_384, 65_536, 262_144, 262_145, u32::MAX];

/// One generated admission input.
#[derive(Clone, Debug)]
pub(super) struct AdmissionCase {
    pub(super) target: BlobId,
    pub(super) entries: Vec<LayoutEntry>,
    pub(super) limit: LayoutEntryLimit,
}

impl AdmissionCase {
    pub(super) const fn new(
        target: BlobId,
        entries: Vec<LayoutEntry>,
        limit: LayoutEntryLimit,
    ) -> Self {
        Self {
            target,
            entries,
            limit,
        }
    }
}

/// Deterministic xorshift case source; the seed fully replays a run.
pub(super) struct CaseGenerator {
    state: u64,
}

impl CaseGenerator {
    pub(super) const fn new(seed: u64) -> Self {
        Self { state: seed | 1 }
    }

    const fn next(&mut self) -> u64 {
        self.state ^= self.state.wrapping_shl(13);
        self.state ^= self.state.wrapping_shr(7);
        self.state ^= self.state.wrapping_shl(17);
        self.state
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next().checked_rem(bound).unwrap_or(0)
    }

    fn length(&mut self) -> Result<u32, String> {
        if self.below(4) != 0 {
            let lawful = self.below(262_144 - 16_384 + 1).saturating_add(16_384);
            return u32::try_from(lawful).map_err(|error| error.to_string());
        }
        let class = usize::try_from(self.below(8)).map_err(|error| error.to_string())?;
        LENGTH_CLASSES
            .get(class)
            .copied()
            .ok_or_else(|| "length class".to_owned())
    }

    fn offset(&mut self, contiguous: u64) -> u64 {
        match self.below(16) {
            0 => contiguous.saturating_add(self.below(1_000).saturating_add(1)),
            1 => contiguous.saturating_sub(self.below(1_000).saturating_add(1)),
            2 => u64::MAX.saturating_sub(self.below(300_000)),
            _ => contiguous,
        }
    }

    pub(super) fn next_case(&mut self) -> Result<AdmissionCase, String> {
        let count = self.below(MAXIMUM_ENTRIES.saturating_add(1));
        let mut entries = Vec::new();
        let mut contiguous = 0_u64;
        for _ in 0..count {
            let length = self.length()?;
            let offset = self.offset(contiguous);
            entries.push(entry(offset, length));
            contiguous = offset.saturating_add(u64::from(length));
        }
        let target_length = match self.below(8) {
            0 => 0,
            1 => contiguous.saturating_add(1),
            2 => contiguous.saturating_sub(1),
            3 => self.next(),
            _ => contiguous,
        };
        let limit = self.limit(count)?;
        Ok(AdmissionCase::new(target(target_length), entries, limit))
    }

    fn limit(&mut self, count: u64) -> Result<LayoutEntryLimit, String> {
        let value = match self.below(6) {
            0 => 0,
            1 => 1,
            2 => count.saturating_sub(1),
            3 => count,
            _ => u64::from(LayoutEntryLimit::MAXIMUM.get()),
        };
        let value = u32::try_from(value).map_err(|error| error.to_string())?;
        LayoutEntryLimit::new(value).map_err(|error| error.to_string())
    }
}

/// The outcome kinds every generated corpus must witness.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum OutcomeClass {
    Admitted,
    EntryLimitExceeded,
    EmptyBlobHasEntries,
    NonemptyBlobHasNoEntries,
    FirstOffsetNotZero,
    Gap,
    Overlap,
    ProfileLengthOutOfBounds,
    AggregateLengthMismatch,
    Other,
}

impl OutcomeClass {
    const REACHABLE: [Self; 9] = [
        Self::Admitted,
        Self::EntryLimitExceeded,
        Self::EmptyBlobHasEntries,
        Self::NonemptyBlobHasNoEntries,
        Self::FirstOffsetNotZero,
        Self::Gap,
        Self::Overlap,
        Self::ProfileLengthOutOfBounds,
        Self::AggregateLengthMismatch,
    ];

    pub(super) const fn of(outcome: &Outcome) -> Self {
        match outcome {
            Ok(_) => Self::Admitted,
            Err(LayoutValidationError::EntryLimitExceeded { .. }) => Self::EntryLimitExceeded,
            Err(LayoutValidationError::EmptyBlobHasEntries { .. }) => Self::EmptyBlobHasEntries,
            Err(LayoutValidationError::NonemptyBlobHasNoEntries) => Self::NonemptyBlobHasNoEntries,
            Err(LayoutValidationError::FirstOffsetNotZero { .. }) => Self::FirstOffsetNotZero,
            Err(LayoutValidationError::Gap { .. }) => Self::Gap,
            Err(LayoutValidationError::Overlap { .. }) => Self::Overlap,
            Err(LayoutValidationError::ProfileLengthOutOfBounds { .. }) => {
                Self::ProfileLengthOutOfBounds
            }
            Err(LayoutValidationError::AggregateLengthMismatch { .. }) => {
                Self::AggregateLengthMismatch
            }
            Err(_) => Self::Other,
        }
    }
}

/// Witness counts per outcome class over one generated corpus.
#[derive(Default)]
pub(super) struct WitnessTally {
    counts: std::collections::BTreeMap<OutcomeClass, usize>,
}

impl WitnessTally {
    pub(super) fn record(&mut self, class: OutcomeClass) {
        let count = self.counts.entry(class).or_insert(0);
        *count = count.saturating_add(1);
    }

    pub(super) fn assert_every_reachable_class_witnessed(&self) {
        for class in OutcomeClass::REACHABLE {
            let witnessed = self.counts.get(&class).copied().unwrap_or(0);
            assert!(
                witnessed > 0,
                "no generated case reached {class:?}: {:?}",
                self.counts
            );
        }
    }
}

/// Checks both incremental paths against the batch reference and, on
/// disagreement, fails with a minimized counterexample and its replay seed.
pub(super) fn assert_agreement(
    case: &AdmissionCase,
    seed: u64,
    number: usize,
) -> Result<(), String> {
    if agrees(case)? {
        return Ok(());
    }
    let minimal = reduce(case.clone())?;
    let expected = projection(&batch_reference(&minimal))?;
    let counted = projection(&counted_admission(&minimal))?;
    let streamed = projection(&streaming_admission(&minimal))?;
    Err(format!(
        "seed {seed:#x} case {number} disagrees; minimized to {minimal:?}\n\
         batch:    {expected}\ncounted:  {counted}\nstreamed: {streamed}"
    ))
}

fn agrees(case: &AdmissionCase) -> Result<bool, String> {
    let expected = projection(&batch_reference(case))?;
    let counted = projection(&counted_admission(case))?;
    let streamed = projection(&streaming_admission(case))?;
    Ok(counted == expected && streamed == streaming_expectation(case)?)
}

/// Deletes entries one at a time while the disagreement persists.
fn reduce(mut case: AdmissionCase) -> Result<AdmissionCase, String> {
    let mut position = 0_usize;
    while position < case.entries.len() {
        let mut candidate = case.clone();
        candidate.entries.remove(position);
        if agrees(&candidate)? {
            position = position.saturating_add(1);
        } else {
            case = candidate;
        }
    }
    Ok(case)
}
