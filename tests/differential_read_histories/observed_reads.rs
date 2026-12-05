//! This module owns the per-adapter projection of read results onto the
//! shared observation vocabulary, and the reference store's projection.
//!
//! Each adapter states, for its own error and receipt types, which shared
//! refusal an error is and which shared fields a receipt carries. A
//! projection answers `None` for every error it does not name; the runner
//! turns that into an unclassified finding, so nothing is skipped. The two
//! free functions project the domain read errors both adapters build on;
//! they deliberately leave the missing-identity variants to each adapter,
//! because the adapters report absence at different levels of their types.

use keep::{
    ContentReads, RangePlanError, RangeReadError, RangeReadReceipt, ReconstructionError,
    ReconstructionReceipt, ReferenceStore,
};

use super::observation::Refusal;

/// A read view whose results map onto the shared vocabulary.
pub(super) trait ObservedReads: ContentReads {
    /// The shared class of a reconstruction error, or `None` if it has none.
    fn reconstruction_refusal(error: &Self::ReconstructionError) -> Option<Refusal>;

    /// The shared class of a range error, or `None` if it has none.
    fn range_refusal(error: &Self::RangeError) -> Option<Refusal>;

    /// The receipt fields both adapters promise for a reconstruction.
    fn reconstruction_evidence(receipt: Self::ReconstructionReceipt) -> ReconstructionReceipt;

    /// The receipt fields both adapters promise for a range read.
    fn range_evidence(receipt: Self::RangeReceipt) -> RangeReadReceipt;
}

/// The output refusals of the reconstruction core.
pub(super) fn reconstruction_output_refusal(error: &ReconstructionError) -> Option<Refusal> {
    match error {
        ReconstructionError::WriteZero {
            layout,
            bytes_written,
        } => Some(Refusal::OutputStalled {
            layout: *layout,
            bytes_written: bytes_written.get(),
        }),
        ReconstructionError::Write {
            layout,
            bytes_written,
            source,
        } => Some(Refusal::OutputFailed {
            layout: *layout,
            bytes_written: bytes_written.get(),
            kind: source.kind(),
        }),
        _ => None,
    }
}

/// The planning and output refusals of the range core.
pub(super) fn range_core_refusal(error: &RangeReadError) -> Option<Refusal> {
    match error {
        RangeReadError::RangePlan(RangePlanError::OutOfBounds {
            requested,
            target_length,
        }) => Some(Refusal::RangeOutOfBounds {
            requested: *requested,
            target_length: *target_length,
        }),
        RangeReadError::WriteZero {
            layout,
            bytes_written,
        } => Some(Refusal::OutputStalled {
            layout: *layout,
            bytes_written: bytes_written.get(),
        }),
        RangeReadError::Write {
            layout,
            bytes_written,
            source,
        } => Some(Refusal::OutputFailed {
            layout: *layout,
            bytes_written: bytes_written.get(),
            kind: source.kind(),
        }),
        _ => None,
    }
}

/// The reference store reports absence in the domain error enums themselves.
impl ObservedReads for ReferenceStore {
    fn reconstruction_refusal(error: &ReconstructionError) -> Option<Refusal> {
        match error {
            ReconstructionError::BlobMissing { requested } => Some(Refusal::BlobAbsent {
                requested: *requested,
            }),
            ReconstructionError::LayoutMissing { requested } => Some(Refusal::LayoutAbsent {
                requested: *requested,
            }),
            other => reconstruction_output_refusal(other),
        }
    }

    fn range_refusal(error: &RangeReadError) -> Option<Refusal> {
        match error {
            RangeReadError::BlobMissing { requested } => Some(Refusal::BlobAbsent {
                requested: *requested,
            }),
            RangeReadError::LayoutMissing { requested } => Some(Refusal::LayoutAbsent {
                requested: *requested,
            }),
            other => range_core_refusal(other),
        }
    }

    fn reconstruction_evidence(receipt: ReconstructionReceipt) -> ReconstructionReceipt {
        receipt
    }

    fn range_evidence(receipt: RangeReadReceipt) -> RangeReadReceipt {
        receipt
    }
}
