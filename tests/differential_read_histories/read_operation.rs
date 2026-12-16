//! This module owns one read operation of a history: a call on the read
//! port with every argument fixed.
//!
//! An operation carries typed identities and a validated range, so a history
//! is replayable as written and a range `ByteRange::new` refuses cannot be
//! expressed. Its text form prints identities in their canonical text.

use std::fmt;

use keep::{BlobId, ByteRange, LayoutId};

use super::output_sink::OutputSink;

/// One call on `ContentReads`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ReadOperation {
    /// `contains_blob(target)`.
    ContainsBlob {
        /// The blob asked about.
        target: BlobId,
    },
    /// `reconstruct(target, sink)`.
    Reconstruct {
        /// The blob requested.
        target: BlobId,
        /// The output behaviour.
        sink: OutputSink,
    },
    /// `reconstruct_layout(layout_id, sink)`.
    ReconstructLayout {
        /// The exact layout requested.
        layout_id: LayoutId,
        /// The output behaviour.
        sink: OutputSink,
    },
    /// `read_range(target, requested, sink)`.
    ReadRange {
        /// The blob requested.
        target: BlobId,
        /// The exact range requested.
        requested: ByteRange,
        /// The output behaviour.
        sink: OutputSink,
    },
    /// `read_layout_range(layout_id, requested, sink)`.
    ReadLayoutRange {
        /// The exact layout requested.
        layout_id: LayoutId,
        /// The exact range requested.
        requested: ByteRange,
        /// The output behaviour.
        sink: OutputSink,
    },
}

impl ReadOperation {
    /// The requested range, for the two range operations.
    pub(super) const fn requested(self) -> Option<ByteRange> {
        match self {
            Self::ReadRange { requested, .. } | Self::ReadLayoutRange { requested, .. } => {
                Some(requested)
            }
            Self::ContainsBlob { .. }
            | Self::Reconstruct { .. }
            | Self::ReconstructLayout { .. } => None,
        }
    }

    /// The output behaviour, for every operation that writes.
    pub(super) const fn sink(self) -> Option<OutputSink> {
        match self {
            Self::ContainsBlob { .. } => None,
            Self::Reconstruct { sink, .. }
            | Self::ReconstructLayout { sink, .. }
            | Self::ReadRange { sink, .. }
            | Self::ReadLayoutRange { sink, .. } => Some(sink),
        }
    }

    /// The same operation over another range; non-range operations are unchanged.
    pub(super) const fn with_requested(self, requested: ByteRange) -> Self {
        match self {
            Self::ReadRange { target, sink, .. } => Self::ReadRange {
                target,
                requested,
                sink,
            },
            Self::ReadLayoutRange {
                layout_id, sink, ..
            } => Self::ReadLayoutRange {
                layout_id,
                requested,
                sink,
            },
            Self::ContainsBlob { .. }
            | Self::Reconstruct { .. }
            | Self::ReconstructLayout { .. } => self,
        }
    }

    /// The same operation into another sink; `contains_blob` is unchanged.
    pub(super) const fn with_sink(self, sink: OutputSink) -> Self {
        match self {
            Self::ContainsBlob { .. } => self,
            Self::Reconstruct { target, .. } => Self::Reconstruct { target, sink },
            Self::ReconstructLayout { layout_id, .. } => {
                Self::ReconstructLayout { layout_id, sink }
            }
            Self::ReadRange {
                target, requested, ..
            } => Self::ReadRange {
                target,
                requested,
                sink,
            },
            Self::ReadLayoutRange {
                layout_id,
                requested,
                ..
            } => Self::ReadLayoutRange {
                layout_id,
                requested,
                sink,
            },
        }
    }
}

impl fmt::Display for ReadOperation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ContainsBlob { target } => write!(formatter, "contains_blob {target}"),
            Self::Reconstruct { target, sink } => {
                write!(formatter, "reconstruct {target} sink={sink}")
            }
            Self::ReconstructLayout { layout_id, sink } => {
                write!(formatter, "reconstruct_layout {layout_id} sink={sink}")
            }
            Self::ReadRange {
                target,
                requested,
                sink,
            } => write!(
                formatter,
                "read_range {target} offset={} length={} sink={sink}",
                requested.offset(),
                requested.length()
            ),
            Self::ReadLayoutRange {
                layout_id,
                requested,
                sink,
            } => write!(
                formatter,
                "read_layout_range {layout_id} offset={} length={} sink={sink}",
                requested.offset(),
                requested.length()
            ),
        }
    }
}
