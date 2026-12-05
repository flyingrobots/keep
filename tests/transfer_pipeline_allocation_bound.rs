//! Transfer pipeline allocation laws across blob sizes, measured against the
//! library as shipped: what the pipeline allocates does not grow with the
//! blob it moves.
//!
//! Read-to-write allocates nothing beyond the sink, and copy-to-write's
//! transient allocation (its peak minus what the destination retains) stays
//! under one stated bound, at 1 MiB, 4 MiB and 16 MiB. A caller-owned copy
//! loop is measured the same way as the positive control: its transient
//! allocation is at least the whole blob at every size, so the measurement
//! would see a pipeline that buffered one.
//!
//! Size class: small. One process, memory only, no filesystem, network,
//! spawned thread or sleep. Allocation is counted per thread by
//! `allocation-counter`, so the laws need no serial execution.

use std::error::Error;
use std::io::Cursor;

use allocation_counter::{AllocationInfo, measure};
use keep::{
    FastCdc, LayoutEntryLimit, NeverCancelled, PublishedBlob, ReferenceStore,
    ReferenceStoreCapacity, StagingLimits, TransferBounds, TransferWindow, WriteSink, copy_layout,
    transfer_layout,
};

const MEBIBYTE: usize = 1_048_576;

/// Blob sizes the laws quantify over: a sixteenfold span, each larger than
/// the bound, so whole-blob buffering cannot hide under it at any of them.
const BLOB_BYTES: [usize; 3] = [MEBIBYTE, 4 * MEBIBYTE, 16 * MEBIBYTE];

/// The most copy-to-write may hold beyond what the destination retains.
///
/// Oracle: the destination stages one chunk at a time, and a chunk is at
/// most `FastCdc::MAXIMUM_CHUNK_LENGTH` (262,144 bytes), so the scratch for
/// one chunk is the expected transient. Measured on 2026-12-05 it was
/// 259,592, 259,632, 259,496 and 257,976 bytes at 1, 4, 16 and 32 MiB. The
/// bound is two maximum chunks, 524,288 bytes: about twice the measurement,
/// so allocator and layout bookkeeping cannot trip it, and half the smallest
/// blob, so one buffered blob always does.
fn transient_bound() -> u64 {
    u64::from(FastCdc::MAXIMUM_CHUNK_LENGTH.get()).saturating_mul(2)
}

fn deterministic_bytes(length: usize) -> Vec<u8> {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            u8::try_from(state & 0xff).unwrap_or_default()
        })
        .collect()
}

const fn empty_store(length: usize) -> ReferenceStore {
    ReferenceStore::new(ReferenceStoreCapacity::new(length.saturating_mul(2)))
}

/// Publishes `length` deterministic bytes and drops the input, so one size
/// holds at most a source and a destination at a time.
fn published(length: usize) -> Result<(ReferenceStore, PublishedBlob), Box<dyn Error>> {
    let bytes = deterministic_bytes(length);
    let mut store = empty_store(length);
    let staged = store.stage(&mut Cursor::new(&bytes), LayoutEntryLimit::MAXIMUM)?;
    let blob = staged.commit(&mut store)?;
    Ok((store, blob))
}

/// Peak allocation minus what is still held when the operation returns:
/// what the operation needed in passing, beyond what the destination keeps.
fn transient_bytes(observed: &AllocationInfo) -> Result<u64, Box<dyn Error>> {
    let retained = u64::try_from(observed.bytes_current)?;
    observed
        .bytes_max
        .checked_sub(retained)
        .ok_or_else(|| "the peak is below what is retained".into())
}

#[test]
fn read_to_write_allocates_nothing_at_any_blob_size() -> Result<(), Box<dyn Error>> {
    let mut allocating = Vec::new();
    for length in BLOB_BYTES {
        let (store, blob) = published(length)?;
        // The sink owns its whole capacity before the measurement starts, and
        // really takes the bytes: an optimizer may erase a buffer whose only
        // reader is `std::io::sink`, which would hide a buffering pipeline.
        let mut sink = WriteSink::new(Vec::with_capacity(length));
        let mut outcome = None;
        let observed = measure(|| {
            outcome = Some(transfer_layout(
                &store,
                blob.layout_id(),
                &mut sink,
                TransferBounds::new(TransferWindow::ONE, &NeverCancelled),
            ));
        });
        let receipt = outcome.ok_or("no outcome")??;
        assert_eq!(receipt.bytes(), u64::try_from(length)?);
        assert_eq!(sink.into_inner().len(), length);
        if observed != AllocationInfo::default() {
            allocating.push((length, observed.bytes_total));
        }
    }
    assert_eq!(
        allocating,
        [],
        "read-to-write allocated at these (blob bytes, allocated bytes)"
    );
    Ok(())
}

#[test]
fn copy_to_write_holds_its_transient_allocation_under_one_bound_at_any_blob_size()
-> Result<(), Box<dyn Error>> {
    let limits = StagingLimits::entries(LayoutEntryLimit::MAXIMUM);
    let mut over_bound = Vec::new();
    for length in BLOB_BYTES {
        let (source, blob) = published(length)?;
        let mut destination = empty_store(length);
        let mut outcome = None;
        let observed = measure(|| {
            outcome = Some(copy_layout(
                &source,
                blob.layout_id(),
                &mut destination,
                limits,
            ));
        });
        let receipt = outcome.ok_or("no outcome")??;
        assert_eq!(receipt.target(), blob.target());
        let transient = transient_bytes(&observed)?;
        if transient > transient_bound() {
            over_bound.push((length, transient));
        }
    }
    assert_eq!(
        over_bound,
        [],
        "copy-to-write exceeded the {}-byte bound at these (blob bytes, transient bytes)",
        transient_bound()
    );
    Ok(())
}

#[test]
fn a_caller_owned_copy_loop_holds_the_whole_blob_at_every_blob_size() -> Result<(), Box<dyn Error>>
{
    let limits = StagingLimits::entries(LayoutEntryLimit::MAXIMUM);
    for length in BLOB_BYTES {
        let (source, blob) = published(length)?;
        let mut destination = empty_store(length);
        let mut outcome = None;
        let observed = measure(|| {
            outcome = Some(caller_owned_copy_loop(
                &source,
                blob,
                &mut destination,
                limits,
            ));
        });
        outcome.ok_or("no outcome")??;
        // Oracle: the loop's buffer holds every byte of the blob while the
        // destination stages it, so the transient is at least the blob.
        let transient = transient_bytes(&observed)?;
        assert!(
            transient >= u64::try_from(length)?,
            "the copy loop held {transient} transient bytes moving {length} bytes: {observed:?}"
        );
    }
    Ok(())
}

/// What a caller does without the pipeline: reconstruct into an owned
/// buffer, then stage that buffer into the destination.
fn caller_owned_copy_loop(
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
