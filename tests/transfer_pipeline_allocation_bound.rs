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
//!
//! The law bodies, bounds and oracles live in `tests/support/` and are
//! shared with the large-input lane (`tests/large_input_lane.rs`), which
//! runs the same laws at 64 and 256 MiB in release.

#[path = "support/large_input_sources.rs"]
mod large_input_sources;
#[path = "support/transfer_allocation_bounds.rs"]
mod transfer_allocation_bounds;
#[path = "support/transfer_allocation_laws.rs"]
mod transfer_allocation_laws;

use std::error::Error;

const MEBIBYTE: usize = 1_048_576;

/// Blob sizes the laws quantify over: a sixteenfold span, each larger than
/// the bound, so whole-blob buffering cannot hide under it at any of them.
const BLOB_BYTES: [usize; 3] = [MEBIBYTE, 4 * MEBIBYTE, 16 * MEBIBYTE];

#[test]
fn read_to_write_allocates_nothing_at_the_tested_blob_sizes() -> Result<(), Box<dyn Error>> {
    transfer_allocation_laws::read_to_write_allocates_nothing(&BLOB_BYTES)
}

#[test]
fn copy_to_write_holds_its_transient_allocation_under_one_bound_at_the_tested_blob_sizes()
-> Result<(), Box<dyn Error>> {
    transfer_allocation_laws::copy_to_write_transient_stays_under_the_bound(&BLOB_BYTES)
}

#[test]
fn copy_to_write_leaves_only_the_blob_and_its_bookkeeping_allocated_at_the_tested_blob_sizes()
-> Result<(), Box<dyn Error>> {
    transfer_allocation_laws::copy_to_write_retains_only_the_blob_and_its_bookkeeping(&BLOB_BYTES)
}

#[test]
fn a_caller_owned_copy_loop_holds_the_whole_blob_at_every_blob_size() -> Result<(), Box<dyn Error>>
{
    transfer_allocation_laws::a_caller_owned_copy_loop_holds_the_whole_blob(&BLOB_BYTES)
}
