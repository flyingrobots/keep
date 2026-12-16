//! This module owns the coordinates of the sampled transfer comparison: the
//! operation, the path that performs it, and which path leads a run, with
//! the stable names the sample records use for each.

/// The transfer operation a comparison times.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransferOperation {
    /// A published layout delivered into a writer.
    ReadToWrite,
    /// A published layout copied into a second store.
    CopyToWrite,
}

impl TransferOperation {
    /// Admits a record name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [Self::ReadToWrite, Self::CopyToWrite]
            .into_iter()
            .find(|operation| operation.name() == name)
    }

    /// The stable record name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ReadToWrite => "read-to-write",
            Self::CopyToWrite => "copy-to-write",
        }
    }
}

/// The code that performs an operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransferPath {
    /// The transfer pipeline: `transfer_layout` into a `WriteSink`, or
    /// `copy_layout`.
    Pipeline,
    /// The same-run baseline: reconstruct into a caller-owned buffer, then
    /// write or stage the buffer.
    CopyLoop,
}

impl TransferPath {
    /// Admits a record name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Pipeline, Self::CopyLoop]
            .into_iter()
            .find(|path| path.name() == name)
    }

    /// The stable record name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pipeline => "pipeline",
            Self::CopyLoop => "copy-loop",
        }
    }
}

/// Which path runs first in every timed pair of a run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransferRunOrder {
    /// The pipeline, then the copy loop.
    PipelineFirst,
    /// The copy loop, then the pipeline.
    CopyLoopFirst,
}

impl TransferRunOrder {
    /// Admits a record name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "pipeline-first" => Some(Self::PipelineFirst),
            "copy-loop-first" => Some(Self::CopyLoopFirst),
            _ => None,
        }
    }

    /// The stable record name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::PipelineFirst => "pipeline-first",
            Self::CopyLoopFirst => "copy-loop-first",
        }
    }

    /// The paths of one pair, lead first.
    pub(super) const fn paths(self) -> [TransferPath; 2] {
        match self {
            Self::PipelineFirst => [TransferPath::Pipeline, TransferPath::CopyLoop],
            Self::CopyLoopFirst => [TransferPath::CopyLoop, TransferPath::Pipeline],
        }
    }
}
