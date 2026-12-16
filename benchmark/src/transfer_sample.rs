//! This module owns the sampled transfer comparison's schedule and its
//! per-sample clocks: which workload runs when, and what one sample records.
//!
//! Each comparison (one operation at one input length) publishes its input
//! once, warms both paths, then times pairs: the run order's lead path, then
//! the other path, so the pipeline and its copy-loop baseline share the run
//! and alternate within it. The runner alternates the lead across runs.
//!
//! A sample records two clocks over the same interval. Elapsed time is
//! `Instant` wall-clock time. CPU time is the harness process's CPU clock
//! (`CLOCK_PROCESS_CPUTIME_ID`, user plus system, all threads); the harness
//! runs no other thread while a sample is timed, so it is the workload's CPU.

use std::hint::black_box;
use std::time::Instant;

use cpu_time::ProcessTime;

use crate::transfer_comparison::PublishedInput;
use crate::{TransferOperation, TransferPath, TransferRunOrder, TransferSampleError};

/// The input lengths every run compares, in schedule order.
pub(super) const INPUT_LENGTHS: [usize; 2] = [1_048_576, 4_194_304];
/// The operations every run compares, in schedule order.
pub(super) const OPERATIONS: [TransferOperation; 2] = [
    TransferOperation::ReadToWrite,
    TransferOperation::CopyToWrite,
];

const MAXIMUM_SAMPLES: usize = 100_000;
const MAXIMUM_WARMUP: usize = 10_000;

/// Timed pairs and untimed warmup pairs per comparison.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TransferSampleSettings {
    samples: usize,
    warmup: usize,
}

impl TransferSampleSettings {
    /// Admits `samples` timed pairs (1 to 100,000) and `warmup` untimed
    /// pairs (0 to 10,000) per comparison.
    ///
    /// # Errors
    ///
    /// Returns [`TransferSampleError::InvalidSampleCount`] or
    /// [`TransferSampleError::InvalidWarmupCount`] outside those bounds.
    pub const fn new(samples: usize, warmup: usize) -> Result<Self, TransferSampleError> {
        if samples == 0 || samples > MAXIMUM_SAMPLES {
            return Err(TransferSampleError::InvalidSampleCount {
                minimum: 1,
                maximum: MAXIMUM_SAMPLES,
                observed: samples,
            });
        }
        if warmup > MAXIMUM_WARMUP {
            return Err(TransferSampleError::InvalidWarmupCount {
                maximum: MAXIMUM_WARMUP,
                observed: warmup,
            });
        }
        Ok(Self { samples, warmup })
    }

    /// Timed pairs per comparison.
    pub const fn samples(self) -> usize {
        self.samples
    }
}

/// One timed iteration of one workload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct TransferSample {
    pub(super) length: usize,
    pub(super) operation: TransferOperation,
    pub(super) path: TransferPath,
    pub(super) pair: usize,
    pub(super) elapsed_ns: u128,
    pub(super) process_cpu_ns: u128,
}

/// Runs every comparison under `order` and returns every sample in the
/// order it was taken.
pub(super) fn collect(
    order: TransferRunOrder,
    settings: TransferSampleSettings,
) -> Result<Vec<TransferSample>, TransferSampleError> {
    let mut samples = Vec::new();
    let total = settings
        .samples
        .checked_mul(INPUT_LENGTHS.len())
        .and_then(|pairs| pairs.checked_mul(OPERATIONS.len()))
        .and_then(|pairs| pairs.checked_mul(2))
        .ok_or(TransferSampleError::SampleCountOverflow {
            samples: settings.samples,
        })?;
    samples
        .try_reserve_exact(total)
        .map_err(|source| TransferSampleError::Allocation {
            target: "samples",
            source,
        })?;
    for length in INPUT_LENGTHS {
        let input = PublishedInput::publish(length)?;
        for operation in OPERATIONS {
            compare(&input, operation, order, settings, &mut samples)?;
        }
    }
    Ok(samples)
}

fn compare(
    input: &PublishedInput,
    operation: TransferOperation,
    order: TransferRunOrder,
    settings: TransferSampleSettings,
    samples: &mut Vec<TransferSample>,
) -> Result<(), TransferSampleError> {
    let paths = order.paths();
    for _ in 0..settings.warmup {
        for path in paths {
            run(input, operation, path)?;
        }
    }
    for pair in 0..settings.samples {
        for path in paths {
            samples.push(measure(input, operation, path, pair)?);
        }
    }
    Ok(())
}

fn measure(
    input: &PublishedInput,
    operation: TransferOperation,
    path: TransferPath,
    pair: usize,
) -> Result<TransferSample, TransferSampleError> {
    let cpu_start = ProcessTime::try_now().map_err(|source| TransferSampleError::CpuClock {
        action: "start",
        source,
    })?;
    let wall_start = Instant::now();
    let outcome = run(input, operation, path);
    let elapsed_ns = wall_start.elapsed().as_nanos();
    let process_cpu_ns = cpu_start
        .try_elapsed()
        .map_err(|source| TransferSampleError::CpuClock {
            action: "stop",
            source,
        })?
        .as_nanos();
    outcome?;
    Ok(TransferSample {
        length: input.length(),
        operation,
        path,
        pair,
        elapsed_ns,
        process_cpu_ns,
    })
}

fn run(
    input: &PublishedInput,
    operation: TransferOperation,
    path: TransferPath,
) -> Result<(), TransferSampleError> {
    match black_box(path) {
        TransferPath::Pipeline => input.run_pipeline(operation),
        TransferPath::CopyLoop => input.run_copy_loop(operation),
    }
}

#[cfg(test)]
#[path = "transfer_sample_tests.rs"]
mod tests;
