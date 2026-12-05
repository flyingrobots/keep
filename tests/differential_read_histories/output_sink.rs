//! This module owns the caller-side output a read operation writes into.
//!
//! A sink either accepts everything, or accepts a fixed number of bytes and
//! then stops in one of the two ways the read contract names: it reports no
//! progress, or it returns an I/O error. What a sink accepted does not depend
//! on how an adapter partitions its `write` calls: it takes bytes until its
//! budget is spent, whatever the size of each call.
//!
//! Every sink counts its `flush` calls. One behaviour accepts every byte and
//! fails each flush, so an adapter that flushes, which the read contract
//! says it does not, is seen twice: in the count, and in whatever it does
//! with the failure.

use std::fmt;
use std::io::{self, ErrorKind, Write};

use super::observed_output::ObservedOutput;

/// The failure kind an erroring sink reports. Not `Interrupted`, which the
/// read cores retry.
pub(super) const SINK_FAILURE_KIND: ErrorKind = ErrorKind::StorageFull;

/// How the output of one operation behaves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum OutputSink {
    /// Accepts every byte; a flush succeeds.
    Unbounded,
    /// Accepts this many bytes, then reports no progress.
    StallsAfter(u64),
    /// Accepts this many bytes, then returns [`SINK_FAILURE_KIND`].
    FailsAfter(u64),
    /// Accepts every byte; a flush returns [`SINK_FAILURE_KIND`].
    FailsFlush,
}

impl OutputSink {
    /// The number of bytes accepted before the sink stops, if it stops.
    pub(super) const fn budget(self) -> Option<u64> {
        match self {
            Self::Unbounded | Self::FailsFlush => None,
            Self::StallsAfter(budget) | Self::FailsAfter(budget) => Some(budget),
        }
    }

    /// The same behaviour with another budget; a sink without one is unchanged.
    pub(super) const fn with_budget(self, budget: u64) -> Self {
        match self {
            Self::Unbounded | Self::FailsFlush => self,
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
            Self::FailsFlush => formatter.write_str("fails-flush"),
        }
    }
}

/// The live output of one operation: every byte the sink accepted, in order,
/// and the number of flushes it was asked for.
pub(super) struct SinkWriter {
    sink: OutputSink,
    accepted: Vec<u8>,
    flushes: usize,
}

impl SinkWriter {
    /// An empty output behaving as `sink` describes.
    pub(super) const fn new(sink: OutputSink) -> Self {
        Self {
            sink,
            accepted: Vec::new(),
            flushes: 0,
        }
    }

    /// What the operation did to this output.
    pub(super) fn into_observed(self) -> ObservedOutput {
        ObservedOutput::new(self.accepted, self.flushes)
    }

    fn remaining(&self) -> usize {
        let accepted = u64::try_from(self.accepted.len()).unwrap_or(u64::MAX);
        self.sink.budget().map_or(usize::MAX, |budget| {
            usize::try_from(budget.saturating_sub(accepted)).unwrap_or(usize::MAX)
        })
    }
}

fn refusal(action: &'static str) -> io::Error {
    io::Error::new(SINK_FAILURE_KIND, action)
}

impl Write for SinkWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let count = self.remaining().min(buffer.len());
        if count == 0 && !buffer.is_empty() {
            return match self.sink {
                OutputSink::FailsAfter(_) => {
                    Err(refusal("the generated sink refuses past its budget"))
                }
                OutputSink::Unbounded | OutputSink::StallsAfter(_) | OutputSink::FailsFlush => {
                    Ok(0)
                }
            };
        }
        let taken = buffer
            .get(..count)
            .ok_or_else(|| io::Error::other("sink budget exceeds the supplied buffer"))?;
        self.accepted.extend_from_slice(taken);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushes = self.flushes.saturating_add(1);
        match self.sink {
            OutputSink::FailsFlush => Err(refusal("the generated sink refuses every flush")),
            OutputSink::Unbounded | OutputSink::StallsAfter(_) | OutputSink::FailsAfter(_) => {
                Ok(())
            }
        }
    }
}
