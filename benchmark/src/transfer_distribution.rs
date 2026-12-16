//! This module owns the distribution summary of one workload's samples:
//! p50, p90, p99 and maximum, computed from every recorded sample.
//!
//! Percentiles are exact nearest-rank values over integer nanoseconds: for
//! `n` samples sorted ascending as `x[1] ..= x[n]`, percentile `p` is
//! `x[k]` with `k = ceil(p * n / 100)`, and the maximum is `x[n]`. Every
//! reported value is an observed sample; nothing is interpolated, and the
//! integer sort has no floating-point ordering to get wrong. The rank
//! arithmetic is checked.

use crate::TransferSampleError;
use crate::measurement_percentile::{Percentile, nearest_rank};

/// p50, p90, p99 and maximum of one metric, in nanoseconds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Distribution {
    pub(super) p50: u128,
    pub(super) p90: u128,
    pub(super) p99: u128,
    pub(super) maximum: u128,
}

impl Distribution {
    /// Summarizes `samples`, which this sorts in place.
    pub(super) fn of(samples: &mut [u128]) -> Result<Self, TransferSampleError> {
        if samples.is_empty() {
            return Err(TransferSampleError::EmptyDistribution);
        }
        let p50 = nearest_rank(samples, Percentile::P50)
            .map_err(|source| TransferSampleError::Percentile { source })?;
        let p90 = nearest_rank(samples, Percentile::P90)
            .map_err(|source| TransferSampleError::Percentile { source })?;
        let p99 = nearest_rank(samples, Percentile::P99)
            .map_err(|source| TransferSampleError::Percentile { source })?;
        let maximum = samples
            .last()
            .copied()
            .ok_or(TransferSampleError::EmptyDistribution)?;
        Ok(Self {
            p50,
            p90,
            p99,
            maximum,
        })
    }
}

#[cfg(test)]
#[path = "transfer_distribution_tests.rs"]
mod tests;
