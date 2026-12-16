//! This module owns the bodies of the transfer pipeline's allocation laws,
//! parameterized by blob size so the default target and the large-input
//! lane run the same laws at different sizes.
#![allow(
    clippy::redundant_pub_crate,
    reason = "the allocation-law test binaries consume these private law bodies"
)]

use std::error::Error;

use allocation_counter::{AllocationInfo, measure};
use keep::{
    NeverCancelled, TransferBounds, TransferWindow, WriteSink, copy_layout, transfer_layout,
};

use super::transfer_allocation_bounds::{
    blob_bytes, caller_owned_copy_loop, copy_limits, empty_store, published, published_bytes,
    retained_bound, transient_bound, transient_bytes,
};

/// Read-to-write delivers the published bytes and allocates nothing beyond
/// the sink, during the transfer or after it, at every size.
pub(super) fn read_to_write_allocates_nothing(sizes: &[usize]) -> Result<(), Box<dyn Error>> {
    let mut allocating = Vec::new();
    let mut misdelivered = Vec::new();
    for &length in sizes {
        let input = blob_bytes(length)?;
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

/// Copy-to-write's peak minus retained allocation stays under
/// [`transient_bound`] at every size.
pub(super) fn copy_to_write_transient_stays_under_the_bound(
    sizes: &[usize],
) -> Result<(), Box<dyn Error>> {
    let mut over_bound = Vec::new();
    for &length in sizes {
        let observed = measured_copy(length)?;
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

/// What copy-to-write leaves allocated is the blob plus the slack of
/// [`retained_bound`] at every size.
pub(super) fn copy_to_write_retains_only_the_blob_and_its_bookkeeping(
    sizes: &[usize],
) -> Result<(), Box<dyn Error>> {
    let mut over_bound = Vec::new();
    for &length in sizes {
        let observed = measured_copy(length)?;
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

/// The positive control: a caller-owned copy loop's transient is at least
/// the whole blob at every size, so the measurement sees a pipeline that
/// holds a whole-blob buffer while the destination stages.
pub(super) fn a_caller_owned_copy_loop_holds_the_whole_blob(
    sizes: &[usize],
) -> Result<(), Box<dyn Error>> {
    for &length in sizes {
        let (source, blob) = published(length)?;
        let mut destination = empty_store(length);
        let mut outcome = None;
        let observed = measure(|| {
            outcome = Some(caller_owned_copy_loop(
                &source,
                blob,
                &mut destination,
                copy_limits(),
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

/// Copies one published blob of `length` bytes into an empty destination
/// under measurement, and checks the receipt names the source's target.
fn measured_copy(length: usize) -> Result<AllocationInfo, Box<dyn Error>> {
    let (source, blob) = published(length)?;
    let mut destination = empty_store(length);
    let mut outcome = None;
    let observed = measure(|| {
        outcome = Some(copy_layout(
            &source,
            blob.layout_id(),
            &mut destination,
            copy_limits(),
        ));
    });
    let receipt = outcome.ok_or("no outcome")??;
    assert_eq!(receipt.target(), blob.target());
    Ok(observed)
}
