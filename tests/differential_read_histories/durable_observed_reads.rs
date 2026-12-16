//! This module owns the durable snapshot's projection onto the shared
//! observation vocabulary.
//!
//! The durable adapter reports absence as its own top-level variants and
//! boxes the domain read errors. Only those shapes are classified: a missing
//! identity nested inside a boxed core error, a reconstruction error from a
//! range read, or the reverse, is not a shape the durable contract names, so
//! it stays unclassified and fails the law. The receipt projection drops the
//! `DurableView`, which is evidence about the pinned catalog and retention
//! head and has no in-memory equivalent.

use keep::{
    DurableRangeReadReceipt, DurableReadError, DurableReconstructionReceipt, DurableSnapshot,
    RangeReadReceipt, ReconstructionReceipt,
};

use super::observation::Refusal;
use super::observed_reads::{ObservedReads, range_core_refusal, reconstruction_output_refusal};

const fn absence(error: &DurableReadError) -> Option<Refusal> {
    match error {
        DurableReadError::BlobMissing { requested } => Some(Refusal::BlobAbsent {
            requested: *requested,
        }),
        DurableReadError::LayoutMissing { requested } => Some(Refusal::LayoutAbsent {
            requested: *requested,
        }),
        _ => None,
    }
}

impl ObservedReads for DurableSnapshot {
    fn reconstruction_refusal(error: &DurableReadError) -> Option<Refusal> {
        match error {
            DurableReadError::Reconstruction(source) => reconstruction_output_refusal(source),
            other => absence(other),
        }
    }

    fn range_refusal(error: &DurableReadError) -> Option<Refusal> {
        match error {
            DurableReadError::RangeRead(source) => range_core_refusal(source),
            other => absence(other),
        }
    }

    fn reconstruction_evidence(receipt: DurableReconstructionReceipt) -> ReconstructionReceipt {
        receipt.receipt()
    }

    fn range_evidence(receipt: DurableRangeReadReceipt) -> RangeReadReceipt {
        receipt.receipt()
    }
}
