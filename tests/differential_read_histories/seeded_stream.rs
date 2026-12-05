//! This module owns the deterministic pseudo-random stream every generated
//! value of the differential read laws is drawn from.
//!
//! The stream is a function of its seed alone: no clock, environment,
//! address, thread, or process state enters it, so one recorded seed replays
//! one exact content set and one exact history. It is a 64-bit xorshift, the
//! generator the other generated laws in this repository use; it is not a
//! property-testing dependency and makes no statistical claim beyond visiting
//! varied coordinates.

/// Replaces a seed whose mixed state would be the xorshift fixed point.
const FALLBACK_STATE: u64 = 0x2545_f491_4f6c_dd1d;
/// Separates neighbouring seeds before the first draw.
const SEED_MIX: u64 = 0x9e37_79b9_7f4a_7c15;

/// One seeded stream of 64-bit draws.
pub(super) struct SeededStream {
    state: u64,
}

impl SeededStream {
    /// Starts the stream `seed` names.
    pub(super) const fn new(seed: u64) -> Self {
        let mixed = seed ^ SEED_MIX;
        Self {
            state: if mixed == 0 { FALLBACK_STATE } else { mixed },
        }
    }

    /// The next 64-bit draw.
    pub(super) const fn draw(&mut self) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state
    }

    /// A draw in `0..bound`, or zero when `bound` is zero.
    pub(super) fn below(&mut self, bound: u64) -> u64 {
        self.draw().checked_rem(bound).unwrap_or(0)
    }

    /// A draw in `low..=high`, or `low` when the interval is empty.
    pub(super) fn between(&mut self, low: u64, high: u64) -> u64 {
        let width = high.saturating_sub(low).saturating_add(1);
        low.saturating_add(self.below(width))
    }

    /// An index into a collection of `length` items, or zero when it is empty.
    pub(super) fn index(&mut self, length: usize) -> usize {
        let bound = u64::try_from(length).unwrap_or(u64::MAX);
        usize::try_from(self.below(bound)).unwrap_or(0)
    }

    /// `length` bytes, one per draw.
    pub(super) fn bytes(&mut self, length: usize) -> Vec<u8> {
        (0..length).map(|_| self.draw().to_le_bytes()[0]).collect()
    }
}
