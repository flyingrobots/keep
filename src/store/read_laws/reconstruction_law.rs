//! This module owns the law that a present blob reconstructs to exactly its
//! bytes through both entry points of the port.

use super::membership::require_membership;
use super::{
    ContentDifference, Membership, ReadLaw, ReadLawObservation, ReadLawViolation,
    ReconstructionEntry,
};
use crate::store::ContentReads;
use crate::{BlobId, LayoutId};

const LAW: ReadLaw = ReadLaw::ReconstructsExactly;

/// Holds `view` to exact reconstruction of one present blob.
///
/// The law requires, in this order:
///
/// 1. `contains_blob(target)` answers that the blob is present;
/// 2. `reconstruct(target)` returns a receipt and emits exactly `expected`;
/// 3. `reconstruct_layout(layout_id)` returns a receipt and emits exactly
///    `expected`;
/// 4. the two receipts are equal.
///
/// `layout_id` must be the layout the view's deterministic choice selects
/// for `target`; with one committed layout per blob it is that layout.
///
/// The law calls the adapter, so it blocks and does I/O as the adapter
/// does. It materializes both reconstructions in memory: it allocates
/// twice what the adapter emits. It does not intentionally panic.
///
/// # Errors
///
/// Returns a [`ReadLawViolation`] naming [`ReadLaw::ReconstructsExactly`]
/// and the first requirement that did not hold, with the expected and the
/// observed state.
pub fn reconstructs_exactly<C: ContentReads>(
    view: &C,
    target: BlobId,
    layout_id: LayoutId,
    expected: &[u8],
) -> Result<(), ReadLawViolation<C>> {
    require_membership(view, LAW, target, Membership::Present)?;
    let entry = ReconstructionEntry::Automatic;
    let mut output = Vec::new();
    let automatic = view
        .reconstruct(target, &mut output)
        .map_err(|source| broken(ReadLawObservation::ReconstructionRefused { entry, source }))?;
    require_content(entry, expected, &output)?;
    let entry = ReconstructionEntry::ExactLayout;
    let mut output = Vec::new();
    let exact_layout = view
        .reconstruct_layout(layout_id, &mut output)
        .map_err(|source| broken(ReadLawObservation::ReconstructionRefused { entry, source }))?;
    require_content(entry, expected, &output)?;
    if automatic == exact_layout {
        return Ok(());
    }
    Err(broken(ReadLawObservation::ReceiptMismatch {
        automatic,
        exact_layout,
    }))
}

fn require_content<C: ContentReads>(
    entry: ReconstructionEntry,
    expected: &[u8],
    observed: &[u8],
) -> Result<(), ReadLawViolation<C>> {
    ContentDifference::between(expected, observed).map_or(Ok(()), |difference| {
        Err(broken(ReadLawObservation::ReconstructedContentMismatch {
            entry,
            difference,
        }))
    })
}

const fn broken<C: ContentReads>(observation: ReadLawObservation<C>) -> ReadLawViolation<C> {
    ReadLawViolation::new(LAW, observation)
}
