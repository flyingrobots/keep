//! This module owns the shared vocabulary both adapters' results are mapped
//! onto: what one read operation contractually shows its caller.
//!
//! Two observations are equal exactly when the caller could not tell the two
//! adapters apart by contract. Refusals are typed values that keep their
//! contractual payload, so an adapter that refuses for another reason, or
//! names another identity, range or accepted length, is unequal. An error
//! outside the vocabulary is carried as [`Observation::Unclassified`], which
//! the comparison treats as a finding even when both adapters return it.

use std::fmt;
use std::io::ErrorKind;

use keep::{BlobId, BlobLength, ByteRange, LayoutId, RangeReadReceipt, ReconstructionReceipt};

use super::accepted_bytes::AcceptedBytes;

/// Why a read returned no receipt, in the vocabulary both adapters share.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Refusal {
    /// The view serves no such blob.
    BlobAbsent {
        /// The blob the adapter says it was asked for.
        requested: BlobId,
    },
    /// The view holds no such committed layout.
    LayoutAbsent {
        /// The layout the adapter says it was asked for.
        requested: LayoutId,
    },
    /// The requested range extends beyond its target.
    RangeOutOfBounds {
        /// The range the adapter says it was asked for.
        requested: ByteRange,
        /// The target length the adapter measured it against.
        target_length: BlobLength,
    },
    /// The output reported no progress.
    OutputStalled {
        /// The layout being emitted.
        layout: LayoutId,
        /// The authenticated bytes the adapter counts as already written.
        bytes_written: u64,
    },
    /// The output returned an I/O error.
    OutputFailed {
        /// The layout being emitted.
        layout: LayoutId,
        /// The authenticated bytes the adapter counts as already written.
        bytes_written: u64,
        /// The kind of the caller's own error, preserved as its source.
        kind: ErrorKind,
    },
}

/// What one operation showed its caller.
#[derive(Clone, Eq, PartialEq)]
pub(super) enum Observation {
    /// A membership answer.
    Membership(bool),
    /// A complete reconstruction: the shared receipt fields and the output.
    Reconstructed {
        /// Target, exact layout and emitted length.
        evidence: ReconstructionReceipt,
        /// The bytes the output accepted.
        output: AcceptedBytes,
    },
    /// An exact range read: the shared receipt fields and the output.
    RangeRead {
        /// Target, exact layout, requested range and emitted length.
        evidence: RangeReadReceipt,
        /// The bytes the output accepted.
        output: AcceptedBytes,
    },
    /// A classified refusal and whatever the output accepted before it.
    Refused {
        /// The shared refusal class with its contractual payload.
        refusal: Refusal,
        /// The bytes the output accepted.
        output: AcceptedBytes,
    },
    /// An error outside the shared vocabulary. Always a finding.
    Unclassified {
        /// The adapter's own rendering, for the report only; never compared
        /// as a pass.
        detail: String,
        /// The bytes the output accepted.
        output: AcceptedBytes,
    },
}

impl Observation {
    /// The output the operation's sink accepted, when the operation writes.
    pub(super) const fn output(&self) -> Option<&AcceptedBytes> {
        match self {
            Self::Membership(_) => None,
            Self::Reconstructed { output, .. }
            | Self::RangeRead { output, .. }
            | Self::Refused { output, .. }
            | Self::Unclassified { output, .. } => Some(output),
        }
    }

    /// The outcome class this observation is counted under.
    pub(super) const fn outcome(&self) -> OutcomeClass {
        match self {
            Self::Membership(true) => OutcomeClass::Present,
            Self::Membership(false) => OutcomeClass::NotPresent,
            Self::Reconstructed { .. } => OutcomeClass::Reconstructed,
            Self::RangeRead { .. } => OutcomeClass::RangeRead,
            Self::Refused { refusal, .. } => match refusal {
                Refusal::BlobAbsent { .. } => OutcomeClass::BlobAbsent,
                Refusal::LayoutAbsent { .. } => OutcomeClass::LayoutAbsent,
                Refusal::RangeOutOfBounds { .. } => OutcomeClass::RangeOutOfBounds,
                Refusal::OutputStalled { .. } => OutcomeClass::OutputStalled,
                Refusal::OutputFailed { .. } => OutcomeClass::OutputFailed,
            },
            Self::Unclassified { .. } => OutcomeClass::Unclassified,
        }
    }
}

/// The outcome classes a generated history is required to reach.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum OutcomeClass {
    /// `contains_blob` answered true.
    Present,
    /// `contains_blob` answered false.
    NotPresent,
    /// A complete reconstruction returned a receipt.
    Reconstructed,
    /// A range read returned a receipt.
    RangeRead,
    /// Refused as an absent blob.
    BlobAbsent,
    /// Refused as an absent layout.
    LayoutAbsent,
    /// Refused as a range beyond its target.
    RangeOutOfBounds,
    /// Refused because the output stalled.
    OutputStalled,
    /// Refused because the output failed.
    OutputFailed,
    /// Outside the vocabulary; never reached by a passing history.
    Unclassified,
}

impl OutcomeClass {
    /// Every class a passing history must witness at least once.
    pub(super) const REQUIRED: [Self; 9] = [
        Self::Present,
        Self::NotPresent,
        Self::Reconstructed,
        Self::RangeRead,
        Self::BlobAbsent,
        Self::LayoutAbsent,
        Self::RangeOutOfBounds,
        Self::OutputStalled,
        Self::OutputFailed,
    ];
}

/// Prints identities in their canonical text and ranges as coordinates.
impl fmt::Debug for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BlobAbsent { requested } => write!(formatter, "BlobAbsent({requested})"),
            Self::LayoutAbsent { requested } => write!(formatter, "LayoutAbsent({requested})"),
            Self::RangeOutOfBounds {
                requested,
                target_length,
            } => write!(
                formatter,
                "RangeOutOfBounds(offset={} length={} target_length={target_length})",
                requested.offset(),
                requested.length()
            ),
            Self::OutputStalled {
                layout,
                bytes_written,
            } => write!(
                formatter,
                "OutputStalled(bytes_written={bytes_written} layout={layout})"
            ),
            Self::OutputFailed {
                layout,
                bytes_written,
                kind,
            } => write!(
                formatter,
                "OutputFailed({kind:?} bytes_written={bytes_written} layout={layout})"
            ),
        }
    }
}

/// Prints every compared field, identities in their canonical text.
impl fmt::Debug for Observation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Membership(answer) => write!(formatter, "Membership({answer})"),
            Self::Reconstructed { evidence, output } => write!(
                formatter,
                "Reconstructed(target={} layout={} bytes_written={}; output: {output:?})",
                evidence.target(),
                evidence.layout_id(),
                evidence.bytes_written()
            ),
            Self::RangeRead { evidence, output } => write!(
                formatter,
                "RangeRead(target={} layout={} offset={} length={} bytes_written={}; \
                 output: {output:?})",
                evidence.target(),
                evidence.layout_id(),
                evidence.requested().offset(),
                evidence.requested().length(),
                evidence.bytes_written()
            ),
            Self::Refused { refusal, output } => {
                write!(formatter, "Refused({refusal:?}; output: {output:?})")
            }
            Self::Unclassified { detail, output } => {
                write!(formatter, "Unclassified({detail}; output: {output:?})")
            }
        }
    }
}
