//! This module owns the caller-side output a read operation writes into.
//!
//! A sink either accepts everything, or accepts a fixed number of bytes and
//! then stops in one of the two ways the read contract names: it reports no
//! progress, or it returns an I/O error. What a sink accepted does not depend
//! on how an adapter partitions its `write` calls: it takes bytes until its
//! budget is spent, whatever the size of each call.

use std::fmt;
use std::io::{self, ErrorKind, Write};

/// The failure kind an erroring sink reports. Not `Interrupted`, which the
/// read cores retry.
pub(super) const SINK_FAILURE_KIND: ErrorKind = ErrorKind::StorageFull;

/// How the output of one operation behaves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum OutputSink {
    /// Accepts every byte.
    Unbounded,
    /// Accepts this many bytes, then reports no progress.
    StallsAfter(u64),
    /// Accepts this many bytes, then returns [`SINK_FAILURE_KIND`].
    FailsAfter(u64),
}

impl OutputSink {
    /// The number of bytes accepted before the sink stops, if it stops.
    pub(super) const fn budget(self) -> Option<u64> {
        match self {
            Self::Unbounded => None,
            Self::StallsAfter(budget) | Self::FailsAfter(budget) => Some(budget),
        }
    }

    /// The same behaviour with another budget; an unbounded sink is unchanged.
    pub(super) const fn with_budget(self, budget: u64) -> Self {
        match self {
            Self::Unbounded => Self::Unbounded,
            Self::StallsAfter(_) => Self::StallsAfter(budget),
            Self::FailsAfter(_) => Self::FailsAfter(budget),
        }
    }
}

impl fmt::Display for OutputSink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unbounded => formatter.write_str("unbounded"),
            Self::StallsAfter(budget) => write!(formatter, "stalls-after:{budget}"),
            Self::FailsAfter(budget) => write!(formatter, "fails-after:{budget}"),
        }
    }
}

/// The live output of one operation: every byte the sink accepted, in order.
pub(super) struct SinkWriter {
    sink: OutputSink,
    accepted: Vec<u8>,
}

impl SinkWriter {
    /// An empty output behaving as `sink` describes.
    pub(super) const fn new(sink: OutputSink) -> Self {
        Self {
            sink,
            accepted: Vec::new(),
        }
    }

    /// Every byte accepted so far.
    pub(super) fn into_accepted(self) -> Vec<u8> {
        self.accepted
    }

    fn remaining(&self) -> usize {
        let accepted = u64::try_from(self.accepted.len()).unwrap_or(u64::MAX);
        self.sink.budget().map_or(usize::MAX, |budget| {
            usize::try_from(budget.saturating_sub(accepted)).unwrap_or(usize::MAX)
        })
    }
}

impl Write for SinkWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let count = self.remaining().min(buffer.len());
        if count == 0 && !buffer.is_empty() {
            return match self.sink {
                OutputSink::FailsAfter(_) => Err(io::Error::new(
                    SINK_FAILURE_KIND,
                    "the generated sink refuses past its budget",
                )),
                OutputSink::Unbounded | OutputSink::StallsAfter(_) => Ok(0),
            };
        }
        let taken = buffer
            .get(..count)
            .ok_or_else(|| io::Error::other("sink budget exceeds the supplied buffer"))?;
        self.accepted.extend_from_slice(taken);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
