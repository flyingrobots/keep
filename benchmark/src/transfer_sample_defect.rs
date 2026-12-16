//! This module owns the reasons a recorded sample file is refused.

use std::fmt;

/// What is wrong with one line of a recorded sample file.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransferSampleDefect {
    /// The header line is missing or differs from the expected header.
    Header,
    /// The line does not hold exactly seven tab-separated fields.
    FieldCount,
    /// The order is not a known run order.
    Order,
    /// The line's order differs from the file's first sample line.
    MixedOrder,
    /// The input length is not one the comparison runs.
    InputLength,
    /// The operation is not a known operation.
    Operation,
    /// The path is not a known path.
    Path,
    /// A count or duration is not canonical unsigned decimal.
    Number,
    /// A workload repeats a pair index.
    DuplicatePair,
    /// The file holds a header and no samples.
    Empty,
}

impl fmt::Display for TransferSampleDefect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Header => "the header is missing or wrong",
            Self::FieldCount => "the line does not hold seven fields",
            Self::Order => "unknown run order",
            Self::MixedOrder => "the run order differs from earlier lines",
            Self::InputLength => "unknown input length",
            Self::Operation => "unknown operation",
            Self::Path => "unknown path",
            Self::Number => "a number is not canonical unsigned decimal",
            Self::DuplicatePair => "a workload repeats a pair index",
            Self::Empty => "no samples follow the header",
        })
    }
}
