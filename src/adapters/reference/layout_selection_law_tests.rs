//! Laws for which committed layout of one blob a reference read uses.
//!
//! Size: small. Oracle: the documented rule that automatic selection takes the
//! lowest canonical `LayoutId` (`docs/invariants/authenticated-reconstruction`),
//! computed here independently with `Ord::min` over the two committed
//! identities, and the exact identity each read names in its outcome.
//!
//! These laws are in-crate because the public staging path chunks with the
//! single registered profile, whose deterministic boundaries give one blob
//! exactly one layout. Two committed layouts for one blob are reachable only by
//! committing staged work built from a second, structurally valid layout. That
//! second layout carries content-correct chunks whose boundaries the profile
//! does not emit, so reading it refuses with `ProfileBoundaryMismatch` naming
//! the layout used. The refusal identifies which layout a read selected.
//!
//! Delete when the reference store is removed or a public path can commit two
//! layouts for one blob.

use std::error::Error;
use std::io::Cursor;

use crate::{
    AdmittedLayout, BlobId, ChunkId, LayoutEntryLimit, LayoutId, ReconstructionError,
    ReferenceStore, ReferenceStoreCapacity, RegisteredStorageProfile,
};

use super::StagedBlob;
use super::chunk_index::StagedChunks;
use super::ordered_node_tree::TreeNode;

/// 262,145 zero bytes: the profile cuts at 262,144 then 1.
const BLOB_LENGTH: usize = 262_145;
/// The alternative layout's first boundary, one byte short of the profile's.
const ALTERNATIVE_CUT: usize = 262_143;

type TestResult<T> = Result<T, Box<dyn Error>>;

/// Builds staged work for the blob under the 262,143 + 2 alternative layout.
fn alternative_layout(source: &[u8]) -> TestResult<StagedBlob> {
    let target = BlobId::hash_bytes(source)?;
    let (head, tail) = source.split_at(ALTERNATIVE_CUT);
    let head_id = ChunkId::hash_bytes(head)?;
    let tail_id = ChunkId::hash_bytes(tail)?;
    let tail_offset = u64::try_from(ALTERNATIVE_CUT)?;
    let layout = AdmittedLayout::from_decoded_coordinates(
        target,
        RegisteredStorageProfile::FAST_CDC_64K_V1,
        2,
        [
            (0, head_id.length().get(), *head_id.digest()),
            (tail_offset, tail_id.length().get(), *tail_id.digest()),
        ],
        LayoutEntryLimit::MAXIMUM,
    )?;
    let layout_id = layout.encode_record()?.id();
    let mut chunks = StagedChunks::new();
    drop(chunks.insert_node(TreeNode::boxed(head_id, Box::from(head))));
    drop(chunks.insert_node(TreeNode::boxed(tail_id, Box::from(tail))));
    Ok(StagedBlob::new(layout, layout_id, chunks, source.len()))
}

fn store_with_natural_layout(source: &[u8]) -> TestResult<(ReferenceStore, LayoutId)> {
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(1_048_576));
    let natural = store
        .stage(&mut Cursor::new(source), LayoutEntryLimit::MAXIMUM)?
        .commit(&mut store)?;
    Ok((store, natural.layout_id()))
}

/// Returns the layout an outcome names: the receipt's, or the refusing one's.
fn layout_used(
    outcome: Result<crate::ReconstructionReceipt, ReconstructionError>,
) -> TestResult<LayoutId> {
    match outcome {
        Ok(receipt) => Ok(receipt.layout_id()),
        Err(ReconstructionError::ProfileBoundaryMismatch { layout, .. }) => Ok(layout),
        Err(other) => Err(format!("read named no layout: {other:?}").into()),
    }
}

#[test]
fn automatic_selection_takes_the_lowest_canonical_layout_of_a_blob() -> TestResult<()> {
    let source = vec![0_u8; BLOB_LENGTH];
    let (mut store, natural) = store_with_natural_layout(&source)?;
    let alternative = alternative_layout(&source)?.commit(&mut store)?.layout_id();
    assert_ne!(
        natural, alternative,
        "fixture must hold two distinct layouts"
    );
    let target = BlobId::hash_bytes(&source)?;

    let selected = layout_used(store.reconstruct(target, &mut Vec::new()))?;

    assert_eq!(selected, natural.min(alternative));
    Ok(())
}

#[test]
fn an_exact_request_for_the_other_committed_layout_never_uses_the_selected_one() -> TestResult<()> {
    let source = vec![0_u8; BLOB_LENGTH];
    let (mut store, natural) = store_with_natural_layout(&source)?;
    let alternative = alternative_layout(&source)?.commit(&mut store)?.layout_id();

    for requested in [natural, alternative] {
        let used = layout_used(store.reconstruct_layout(requested, &mut Vec::new()))?;
        assert_eq!(used, requested);
    }
    Ok(())
}

#[test]
fn an_exact_request_for_an_absent_layout_of_a_present_blob_is_refused() -> TestResult<()> {
    let source = vec![0_u8; BLOB_LENGTH];
    let (store, _natural) = store_with_natural_layout(&source)?;
    let absent = alternative_layout(&source)?.layout_id();
    let mut output = Vec::new();

    let refusal = store
        .reconstruct_layout(absent, &mut output)
        .err()
        .ok_or("an absent layout was served from the blob's committed layout")?;

    assert!(
        matches!(refusal, ReconstructionError::LayoutMissing { requested } if requested == absent),
        "absent layout must refuse as LayoutMissing naming it: {refusal:?}"
    );
    assert!(output.is_empty());
    assert!(store.contains_blob(BlobId::hash_bytes(&source)?));
    Ok(())
}
