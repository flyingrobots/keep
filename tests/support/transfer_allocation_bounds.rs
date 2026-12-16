//! This module owns the bounds, fixtures and measurement arithmetic of the
//! transfer pipeline's allocation laws, shared by the default target and
//! the large-input lane.
#![allow(
    clippy::redundant_pub_crate,
    reason = "the sibling law module consumes these private bounds and fixtures"
)]

use std::error::Error;
use std::io::Cursor;

use allocation_counter::AllocationInfo;
use keep::{
    FastCdc, LayoutEntryLimit, PublishedBlob, ReferenceStore, ReferenceStoreCapacity, StagingLimits,
};

use super::large_input_sources::{TRANSFER_SEED, deterministic_bytes};

/// The most copy-to-write may hold beyond what the destination retains.
///
/// Oracle: the destination stages one chunk at a time, and a chunk is at
/// most `FastCdc::MAXIMUM_CHUNK_LENGTH` (262,144 bytes), so the scratch for
/// one chunk is the expected transient. Measured on 2026-12-05 it was
/// 259,592, 259,632, 259,496 and 257,976 bytes at 1, 4, 16 and 32 MiB, the
/// same in debug and release. The bound is one and a half maximum chunks,
/// 393,216 bytes: half a chunk above the measurement, so bookkeeping does
/// not trip it at the tested sizes, and below two chunks, so a pipeline that
/// holds one more maximum chunk while staging (about 521,700 bytes) fails
/// it. It is not a size-independent bound: per-chunk bookkeeping held during
/// the copy grows with the chunk count, and at 1 GiB the transient measured
/// 628,136 bytes, above it.
pub(super) fn transient_bound() -> u64 {
    let chunk = u64::from(FastCdc::MAXIMUM_CHUNK_LENGTH.get());
    chunk.saturating_add(chunk >> 1)
}

/// The most copy-to-write may leave allocated once it has returned.
///
/// Oracle: a `ReferenceStore` destination keeps every byte of the blob once,
/// plus bookkeeping for each chunk and its layout. Measured on 2026-12-05
/// that bookkeeping was 5,296, 10,864 and 34,888 bytes at 1, 4 and 16 MiB:
/// 0.51, 0.26 and 0.21 percent of the blob. The slack is the blob's length
/// over 256 (0.39 percent) plus 4,096 bytes: 8,192, 20,480 and 69,632 bytes,
/// between one and a half and two times the measurement. A pipeline that
/// kept 64 bytes per read, or kept a second copy of the blob, exceeds it at
/// every size.
pub(super) fn retained_bound(length: usize) -> Result<u64, Box<dyn Error>> {
    let blob = u64::try_from(length)?;
    Ok(blob.saturating_add(blob >> 8).saturating_add(4_096))
}

/// The staging limits every copy in these laws uses.
pub(super) const fn copy_limits() -> StagingLimits {
    StagingLimits::entries(LayoutEntryLimit::MAXIMUM)
}

/// The deterministic input of one blob size.
pub(super) fn blob_bytes(length: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    deterministic_bytes(TRANSFER_SEED, length)
}

pub(super) const fn empty_store(length: usize) -> ReferenceStore {
    ReferenceStore::new(ReferenceStoreCapacity::new(length.saturating_mul(2)))
}

pub(super) fn published_bytes(
    bytes: &[u8],
) -> Result<(ReferenceStore, PublishedBlob), Box<dyn Error>> {
    let mut store = empty_store(bytes.len());
    let staged = store.stage(&mut Cursor::new(bytes), LayoutEntryLimit::MAXIMUM)?;
    let blob = staged.commit(&mut store)?;
    Ok((store, blob))
}

/// Publishes `length` deterministic bytes and drops the input, so one size
/// holds at most a source and a destination at a time.
pub(super) fn published(length: usize) -> Result<(ReferenceStore, PublishedBlob), Box<dyn Error>> {
    published_bytes(&blob_bytes(length)?)
}

/// Peak allocation minus what is still held when the operation returns:
/// what the operation needed in passing, beyond what the destination keeps.
/// It reflects only the single highest moment: an earlier buffer freed
/// before that peak, including a whole-blob buffer freed before staging, is
/// absorbed by it (see the module documentation of
/// `tests/transfer_pipeline_allocation_bound.rs`).
pub(super) fn transient_bytes(observed: &AllocationInfo) -> Result<u64, Box<dyn Error>> {
    let retained = u64::try_from(observed.bytes_current)?;
    observed
        .bytes_max
        .checked_sub(retained)
        .ok_or_else(|| "the peak is below what is retained".into())
}

/// What a caller does without the pipeline: reconstruct into an owned
/// buffer, then stage that buffer into the destination.
pub(super) fn caller_owned_copy_loop(
    source: &ReferenceStore,
    blob: PublishedBlob,
    destination: &mut ReferenceStore,
    limits: StagingLimits,
) -> Result<(), Box<dyn Error>> {
    let mut buffer = Vec::new();
    let _read = source.reconstruct_layout(blob.layout_id(), &mut buffer)?;
    let staged = destination.stage_bounded(&mut Cursor::new(&buffer), limits)?;
    let _receipt = staged.commit(destination)?;
    Ok(())
}
