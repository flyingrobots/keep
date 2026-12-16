//! The workload both cross-check binaries measure, and its recorded figures.
//!
//! One binary links the meter and the other links `allocation-counter`,
//! because a binary has exactly one global allocator. Both run this
//! workload and compare against the same constants.
//!
//! Oracle: the constants follow by hand from the requested sizes (class 1).
//! `allocation-counter` 0.8.1 does not override `GlobalAlloc::realloc`, so
//! the trait's default runs: allocate the new block, copy, free the old
//! one. That is the meter's realloc model, so both instruments must agree
//! exactly, including at the reallocation.
#![allow(
    clippy::redundant_pub_crate,
    reason = "the workload is crate-visible to the cross-check law in each binary"
)]

use std::hint::black_box;

const FIRST: usize = 10_000;
const GROWN_FROM: usize = 3_000;
const GROWN_TO: usize = 30_000;
const LATE: usize = 5_000;

/// The live high water: `FIRST + GROWN_FROM + GROWN_TO`, reached during the
/// reallocation, while the old and new blocks are both live.
pub(crate) const LIVE_HIGH_WATER: usize = 43_000;

/// The bytes still allocated when the workload returns: the grown block.
pub(crate) const RETAINED: usize = 30_000;

/// Runs the workload and returns the block it retains.
pub(crate) fn run() -> Vec<u8> {
    let first: Vec<u8> = black_box(Vec::with_capacity(FIRST));
    let mut grown: Vec<u8> = black_box(Vec::with_capacity(GROWN_FROM));
    grown.reserve_exact(GROWN_TO);
    drop(black_box(first));
    drop(black_box(Vec::<u8>::with_capacity(LATE)));
    black_box(grown)
}
