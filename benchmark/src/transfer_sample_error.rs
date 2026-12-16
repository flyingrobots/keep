//! This module owns the typed failures of the sampled transfer comparison.

use std::collections::TryReserveError;
use std::error::Error;
use std::fmt;
use std::io;

use keep::{
    BlobId, CopyError, IngestionError, PublishError, ReconstructionError, TransferError,
    WriteSinkError,
};

use crate::{MeasurementError, TransferSampleDefect};

/// Failure to collect or write sampled transfer evidence.
#[derive(Debug)]
pub enum TransferSampleError {
    /// The timed pair count fell outside its admitted bound.
    InvalidSampleCount {
        /// Smallest admitted count.
        minimum: usize,
        /// Largest admitted count.
        maximum: usize,
        /// Supplied count.
        observed: usize,
    },
    /// The warmup pair count exceeded its admitted bound.
    InvalidWarmupCount {
        /// Largest admitted count.
        maximum: usize,
        /// Supplied count.
        observed: usize,
    },
    /// The run's total sample count does not fit in `usize`.
    SampleCountOverflow {
        /// Timed pairs per comparison.
        samples: usize,
    },
    /// An input length does not fit in `u64`.
    InputLength {
        /// The input length.
        length: usize,
    },
    /// A bounded collection could not be reserved.
    Allocation {
        /// Collection being reserved.
        target: &'static str,
        /// Original reservation failure.
        source: TryReserveError,
    },
    /// Staging an input or a copy-loop destination failed.
    Ingestion {
        /// Input length.
        length: usize,
        /// Original failure.
        source: Box<IngestionError>,
    },
    /// Publishing an input or a copy-loop destination failed.
    Publish {
        /// Input length.
        length: usize,
        /// Original failure.
        source: Box<PublishError>,
    },
    /// The pipeline's read-to-write failed.
    Transfer {
        /// Input length.
        length: usize,
        /// Original failure.
        source: Box<TransferError<WriteSinkError>>,
    },
    /// The pipeline's copy-to-write failed.
    Copy {
        /// Input length.
        length: usize,
        /// Original failure.
        source: Box<CopyError>,
    },
    /// The copy loop's reconstruction failed.
    Reconstruction {
        /// Input length.
        length: usize,
        /// Original failure.
        source: Box<ReconstructionError>,
    },
    /// The copy loop's write of its buffer failed.
    CopyLoopWrite {
        /// Input length.
        length: usize,
        /// Original failure.
        source: io::Error,
    },
    /// A read-to-write delivered a length other than the published one.
    WrongLength {
        /// Published length.
        expected: u64,
        /// Delivered length.
        observed: u64,
    },
    /// A copy-to-write published an identity other than the source's.
    WrongIdentity {
        /// The source's blob.
        expected: BlobId,
        /// The copy's blob.
        observed: BlobId,
    },
    /// The process CPU clock failed.
    CpuClock {
        /// Clock operation that failed.
        action: &'static str,
        /// Original operating-system failure.
        source: io::Error,
    },
    /// A workload had no samples to summarize.
    EmptyDistribution,
    /// Checked percentile arithmetic refused.
    Percentile {
        /// Original failure.
        source: MeasurementError,
    },
    /// Writing evidence failed.
    Output {
        /// Original failure.
        source: io::Error,
    },
    /// Reading recorded samples failed.
    Input {
        /// Original failure.
        source: io::Error,
    },
    /// A run number does not fit in `usize`.
    RunCountOverflow {
        /// Runs in the table.
        runs: usize,
    },
    /// A recorded sample file exceeds the bound admission reads.
    InputTooLarge {
        /// Largest admitted byte count.
        limit: u64,
    },
    /// A recorded sample file is not a valid run record.
    MalformedSamples {
        /// One-based line number of the defect.
        line: usize,
        /// What is wrong with that line.
        kind: TransferSampleDefect,
    },
}

impl fmt::Display for TransferSampleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleCount {
                minimum,
                maximum,
                observed,
            } => write!(
                formatter,
                "sample count {observed} is outside {minimum}..={maximum}"
            ),
            Self::InvalidWarmupCount { maximum, observed } => {
                write!(formatter, "warmup count {observed} exceeds {maximum}")
            }
            Self::SampleCountOverflow { samples } => {
                write!(
                    formatter,
                    "{samples} samples per comparison overflow the run"
                )
            }
            Self::InputLength { length } => write!(formatter, "input length {length} overflows"),
            Self::Allocation { target, .. } => write!(formatter, "could not reserve {target}"),
            Self::Ingestion { length, .. } => write!(formatter, "staging {length} bytes failed"),
            Self::Publish { length, .. } => write!(formatter, "publishing {length} bytes failed"),
            Self::Transfer { length, .. } => {
                write!(formatter, "pipeline read-to-write of {length} bytes failed")
            }
            Self::Copy { length, .. } => {
                write!(formatter, "pipeline copy-to-write of {length} bytes failed")
            }
            Self::Reconstruction { length, .. } => {
                write!(
                    formatter,
                    "copy-loop reconstruction of {length} bytes failed"
                )
            }
            Self::CopyLoopWrite { length, .. } => {
                write!(formatter, "copy-loop write of {length} bytes failed")
            }
            Self::WrongLength { expected, observed } => {
                write!(
                    formatter,
                    "read-to-write delivered {observed} bytes, not {expected}"
                )
            }
            Self::WrongIdentity { .. } => {
                formatter.write_str("copy-to-write published a blob other than its source")
            }
            Self::CpuClock { action, .. } => {
                write!(formatter, "could not {action} the process CPU clock")
            }
            Self::EmptyDistribution => formatter.write_str("a workload has no samples"),
            Self::Percentile { .. } => formatter.write_str("percentile arithmetic refused"),
            Self::Output { .. } => formatter.write_str("writing sample evidence failed"),
            Self::Input { .. } => formatter.write_str("reading recorded samples failed"),
            Self::RunCountOverflow { runs } => {
                write!(formatter, "{runs} runs overflow the run number")
            }
            Self::InputTooLarge { limit } => {
                write!(formatter, "recorded samples exceed {limit} bytes")
            }
            Self::MalformedSamples { line, kind } => {
                write!(formatter, "recorded samples line {line}: {kind}")
            }
        }
    }
}

impl Error for TransferSampleError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Allocation { source, .. } => Some(source),
            Self::Ingestion { source, .. } => Some(source),
            Self::Publish { source, .. } => Some(source),
            Self::Transfer { source, .. } => Some(source),
            Self::Copy { source, .. } => Some(source),
            Self::Reconstruction { source, .. } => Some(source),
            Self::CopyLoopWrite { source, .. }
            | Self::CpuClock { source, .. }
            | Self::Output { source }
            | Self::Input { source } => Some(source),
            Self::Percentile { source } => Some(source),
            Self::InvalidSampleCount { .. }
            | Self::InvalidWarmupCount { .. }
            | Self::SampleCountOverflow { .. }
            | Self::InputLength { .. }
            | Self::WrongLength { .. }
            | Self::WrongIdentity { .. }
            | Self::EmptyDistribution
            | Self::InputTooLarge { .. }
            | Self::RunCountOverflow { .. }
            | Self::MalformedSamples { .. } => None,
        }
    }
}
