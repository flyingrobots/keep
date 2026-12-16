//! Transfer pipeline allocation laws across blob sizes, measured against the
//! library as shipped, at the tested sizes. The transient ceiling is proved
//! only at these sizes: copy-to-write's transient is not independent of blob
//! size, and a release measurement found 628,136 bytes at 1 GiB, above the
//! ceiling (`docs/architecture/content-store/pipeline.md`, "Transient and
//! retained allocation"). These laws do not establish size-independent
//! working memory; that requirement remains open under #72.
//!
//! At 1 MiB, 4 MiB and 16 MiB: read-to-write delivers the published bytes
//! and allocates nothing beyond the sink, during the transfer or after it;
//! copy-to-write's transient allocation (its peak minus what is still held
//! when it returns) stays under one stated bound; and what copy-to-write
//! leaves allocated is the blob plus a stated slack for the destination's
//! bookkeeping, so memory the pipeline kept cannot hide in the subtraction.
//! A caller-owned copy loop is measured the same way as the positive
//! control: its transient allocation is at least the whole blob at every
//! size, so the measurement sees a pipeline that holds a whole-blob buffer
//! while the destination stages.
//!
//! Blind spot: peak minus retained cannot see a whole-blob temporary buffer
//! that is allocated and freed before staging begins. Its peak, about the
//! blob's length, sits under the staging peak (the retained blob plus the
//! scratch), so neither the transient nor the retained law fails. These
//! laws do not rule that pattern out. The stronger measurement obligation
//! transfers to #422.
//!
//! Size class: small. One process, memory only, no filesystem, network,
//! spawned thread or sleep. Allocation is counted per thread by
//! `allocation-counter`, so the laws need no serial execution. The binary
//! takes about 10 s in a debug build and under a second in release,
//! well above the milliseconds the standard asks of a small test where
//! practical: the time is unoptimized chunking and hashing of 21 MiB per
//! law, and the 16 MiB size is the largest the laws test. Size
//! names resources, not duration, and these laws use none beyond memory,
//! so they stay small.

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
/// 259,592, 259,632, 259,496 and 257,976 bytes at 1, 4, 16 and 32 MiB, the
/// same in debug and release. The bound is one and a half maximum chunks,
/// 393,216 bytes: half a chunk above the measurement, so bookkeeping does
/// not trip it at the tested sizes, and below two chunks, so a pipeline that
/// holds one more maximum chunk while staging (about 521,700 bytes) fails
/// it. It is not a size-independent bound: per-chunk bookkeeping held during
/// the copy grows with the chunk count, and at 1 GiB the transient measured
/// 628,136 bytes, above it.
fn transient_bound() -> u64 {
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
fn retained_bound(length: usize) -> Result<u64, Box<dyn Error>> {
    let blob = u64::try_from(length)?;
    Ok(blob.saturating_add(blob >> 8).saturating_add(4_096))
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

fn published_bytes(bytes: &[u8]) -> Result<(ReferenceStore, PublishedBlob), Box<dyn Error>> {
    let mut store = empty_store(bytes.len());
    let staged = store.stage(&mut Cursor::new(bytes), LayoutEntryLimit::MAXIMUM)?;
    let blob = staged.commit(&mut store)?;
    Ok((store, blob))
}

/// Publishes `length` deterministic bytes and drops the input, so one size
/// holds at most a source and a destination at a time.
fn published(length: usize) -> Result<(ReferenceStore, PublishedBlob), Box<dyn Error>> {
    published_bytes(&deterministic_bytes(length))
}

/// Peak allocation minus what is still held when the operation returns:
/// what the operation needed in passing, beyond what the destination keeps.
/// It reflects only the single highest moment: an earlier buffer freed
/// before that peak, including a whole-blob buffer freed before staging, is
/// absorbed by it (see the module documentation).
fn transient_bytes(observed: &AllocationInfo) -> Result<u64, Box<dyn Error>> {
    let retained = u64::try_from(observed.bytes_current)?;
    observed
        .bytes_max
        .checked_sub(retained)
        .ok_or_else(|| "the peak is below what is retained".into())
}

#[test]
fn read_to_write_allocates_nothing_at_the_tested_blob_sizes() -> Result<(), Box<dyn Error>> {
    let mut allocating = Vec::new();
    let mut misdelivered = Vec::new();
    for length in BLOB_BYTES {
        let input = deterministic_bytes(length);
        let (store, blob) = published_bytes(&input)?;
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
        // The blobs are too large to print, so a mismatch is recorded by size.
        if sink.into_inner() != input {
            misdelivered.push(length);
        }
        // Equality with the default covers every counter: nothing allocated
        // during the transfer and nothing still held after it.
        if observed != AllocationInfo::default() {
            allocating.push((length, observed.bytes_total));
        }
    }
    assert_eq!(
        misdelivered,
        [],
        "read-to-write delivered other bytes than were published at these blob sizes"
    );
    assert_eq!(
        allocating,
        [],
        "read-to-write allocated at these (blob bytes, allocated bytes)"
    );
    Ok(())
}

#[test]
fn copy_to_write_holds_its_transient_allocation_under_one_bound_at_the_tested_blob_sizes()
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
fn copy_to_write_leaves_only_the_blob_and_its_bookkeeping_allocated_at_the_tested_blob_sizes()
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
        let retained = u64::try_from(observed.bytes_current)?;
        let bound = retained_bound(length)?;
        if retained > bound {
            over_bound.push((length, retained, bound));
        }
    }
    assert_eq!(
        over_bound,
        [],
        "copy-to-write left more allocated than the blob and its bookkeeping at these \
         (blob bytes, retained bytes, bound)"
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
