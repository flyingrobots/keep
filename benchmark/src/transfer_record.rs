//! This module owns one run of the sampled transfer comparison as evidence:
//! collecting it, and writing its raw samples and its distribution summary
//! as tab-separated text.
//!
//! The raw file holds every timed sample in the order it was taken, so any
//! summary can be recomputed from it. The summary holds, per workload and
//! per clock, the sample count, p50, p90, p99 and maximum. The `elapsed`
//! clock is wall-clock time; the `process-cpu` clock is the harness
//! process's CPU time over the same interval. Neither is labelled as the
//! other.

use std::io::{BufRead, Write};

use crate::transfer_distribution::Distribution;
use crate::transfer_sample::{INPUT_LENGTHS, OPERATIONS, TransferSample, collect};
use crate::transfer_sample_ingress::{SAMPLE_HEADER, read};
use crate::{
    TransferOperation, TransferPath, TransferRunOrder, TransferSampleError, TransferSampleSettings,
};

const SUMMARY_HEADER: &str =
    "order\tinput_bytes\toperation\tpath\tclock\tsamples\tp50_ns\tp90_ns\tp99_ns\tmax_ns";
const PATHS: [TransferPath; 2] = [TransferPath::Pipeline, TransferPath::CopyLoop];

/// Every sample of one run, with the order it ran under.
pub struct TransferSampleRecord {
    order: TransferRunOrder,
    samples: Vec<TransferSample>,
}

impl TransferSampleRecord {
    /// Runs the four workloads at both input lengths under `order`.
    ///
    /// Blocks for the whole run and holds every sample in memory.
    ///
    /// # Errors
    ///
    /// Returns [`TransferSampleError`] when an input cannot be published, a
    /// workload fails or produces wrong output, the CPU clock fails, or the
    /// sample collection cannot be reserved.
    pub fn collect(
        order: TransferRunOrder,
        settings: TransferSampleSettings,
    ) -> Result<Self, TransferSampleError> {
        Ok(Self {
            order,
            samples: collect(order, settings)?,
        })
    }

    /// Writes every raw sample, one line each, after a header line.
    ///
    /// # Errors
    ///
    /// Returns [`TransferSampleError::Output`] when the writer fails.
    pub fn write_samples(&self, output: &mut impl Write) -> Result<(), TransferSampleError> {
        writeln!(output, "{SAMPLE_HEADER}").map_err(output_error)?;
        for sample in &self.samples {
            writeln!(
                output,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                self.order.name(),
                sample.length,
                sample.operation.name(),
                sample.path.name(),
                sample.pair,
                sample.elapsed_ns,
                sample.process_cpu_ns,
            )
            .map_err(output_error)?;
        }
        Ok(())
    }

    /// Writes the distribution of each workload's elapsed and process CPU
    /// time, after a header line.
    ///
    /// # Errors
    ///
    /// Returns [`TransferSampleError`] when a workload has no samples or
    /// the writer fails.
    pub fn write_summary(&self, output: &mut impl Write) -> Result<(), TransferSampleError> {
        writeln!(output, "{SUMMARY_HEADER}").map_err(output_error)?;
        self.write_summary_rows(output, "")
    }

    /// Admits one run's recorded `samples.tsv`.
    ///
    /// Reads the whole file into memory, up to a 64 MiB bound.
    ///
    /// # Errors
    ///
    /// Returns [`TransferSampleError::MalformedSamples`] for the first line
    /// that is not a valid sample record, [`TransferSampleError::Input`] when
    /// reading fails, and [`TransferSampleError::InputTooLarge`] beyond the
    /// bound.
    pub fn read_samples(input: impl BufRead) -> Result<Self, TransferSampleError> {
        let (order, samples) = read(input)?;
        Ok(Self { order, samples })
    }

    /// As [`Self::read_samples`], under a caller-chosen bound of `limit` raw
    /// bytes, line ends included, instead of 64 MiB.
    ///
    /// This is the facade the `keep-fuzz` `transfer_samples` target drives,
    /// so a campaign can reach the byte bound within its input ceiling. It
    /// performs no I/O beyond reading `input` and changes no admission rule.
    ///
    /// # Errors
    ///
    /// As [`Self::read_samples`], with
    /// [`TransferSampleError::InputTooLarge`] beyond `limit`.
    #[cfg(feature = "transfer-sample-fuzz")]
    pub fn read_samples_within(
        input: impl BufRead,
        limit: u64,
    ) -> Result<Self, TransferSampleError> {
        let (order, samples) = crate::transfer_sample_ingress::read_bounded(input, limit)?;
        Ok(Self { order, samples })
    }

    /// Writes several runs' summaries as one table: a leading `run` column
    /// numbers the runs from 1 in the order given, after one header line.
    /// This is the `summary-all.tsv` the five-run script writes.
    ///
    /// # Errors
    ///
    /// As [`Self::write_summary`], plus
    /// [`TransferSampleError::RunCountOverflow`] when a run number does not fit
    /// in `usize`.
    pub fn write_summary_table(
        runs: &[Self],
        output: &mut impl Write,
    ) -> Result<(), TransferSampleError> {
        writeln!(output, "run\t{SUMMARY_HEADER}").map_err(output_error)?;
        for (index, run) in runs.iter().enumerate() {
            let number = index
                .checked_add(1)
                .ok_or(TransferSampleError::RunCountOverflow { runs: runs.len() })?;
            run.write_summary_rows(output, &format!("{number}\t"))?;
        }
        Ok(())
    }

    fn write_summary_rows(
        &self,
        output: &mut impl Write,
        run: &str,
    ) -> Result<(), TransferSampleError> {
        for length in INPUT_LENGTHS {
            for operation in OPERATIONS {
                for path in PATHS {
                    self.write_workload(output, run, (length, operation, path))?;
                }
            }
        }
        Ok(())
    }

    fn write_workload(
        &self,
        output: &mut impl Write,
        run: &str,
        (length, operation, path): (usize, TransferOperation, TransferPath),
    ) -> Result<(), TransferSampleError> {
        let selected = || {
            self.samples.iter().filter(move |sample| {
                sample.length == length && sample.operation == operation && sample.path == path
            })
        };
        let mut elapsed: Vec<u128> = selected().map(|sample| sample.elapsed_ns).collect();
        let mut cpu: Vec<u128> = selected().map(|sample| sample.process_cpu_ns).collect();
        let prefix = format!(
            "{run}{}\t{length}\t{}\t{}",
            self.order.name(),
            operation.name(),
            path.name()
        );
        write_clock(output, &prefix, "elapsed", &mut elapsed)?;
        write_clock(output, &prefix, "process-cpu", &mut cpu)
    }
}

fn write_clock(
    output: &mut impl Write,
    prefix: &str,
    clock: &str,
    samples: &mut [u128],
) -> Result<(), TransferSampleError> {
    let count = samples.len();
    let summary = Distribution::of(samples)?;
    writeln!(
        output,
        "{prefix}\t{clock}\t{count}\t{}\t{}\t{}\t{}",
        summary.p50, summary.p90, summary.p99, summary.maximum
    )
    .map_err(output_error)
}

const fn output_error(source: std::io::Error) -> TransferSampleError {
    TransferSampleError::Output { source }
}

#[cfg(test)]
#[path = "transfer_record_tests.rs"]
mod tests;

#[cfg(all(test, feature = "transfer-sample-fuzz"))]
#[path = "transfer_sample_fuzz_tests.rs"]
mod fuzz_facade_tests;
