//! Reference commit retention law, measured against the library as shipped:
//! one-chunk commits into one store retain no more per commit than `main`
//! retained before #449 and #459, measured by this same harness.
//!
//! Oracle (class 4, differential against a recorded baseline): the
//! acceptance of flyingrobots/keep#459 requires retained memory per
//! one-chunk commit not to exceed the `main` baseline measured in the same
//! run by the same harness. This file uses only the public API, so it
//! compiles unchanged on `main`; `MAIN_RETAINED_PER_COMMIT` is what it
//! measured there (see its documentation). Allocation is counted per thread
//! by `allocation-counter`.
//!
//! Size class: small. One process, memory only, no filesystem, network,
//! spawned thread or sleep.

use std::error::Error;
use std::io::Cursor;

use allocation_counter::measure;
use keep::{LayoutEntryLimit, ReferenceStore, ReferenceStoreCapacity};

/// One-chunk commits per measurement: enough that per-node rounding in
/// the store's indexes averages out.
const COMMITS: u32 = 10_000;

/// Bytes `main` retained per one-chunk commit under this harness.
///
/// Measured on 2026-12-16 at `56db0407` (`main` before #449), debug and
/// release, Apple M1 Pro: 8,991,640 bytes retained over 10,000 commits,
/// 899 bytes per commit (rounded down). The same harness on the #449
/// generation chain (`8bf21acc`) measured 1,436 bytes per commit, and the
/// #459 tree of boxed nodes measures 546.
const MAIN_RETAINED_PER_COMMIT: usize = 899;

#[test]
fn a_one_chunk_commit_retains_no_more_than_main_retained() -> Result<(), Box<dyn Error>> {
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(1_048_576));
    let mut outcome = Ok(());
    let observed = measure(|| {
        outcome = commit_distinct_one_chunk_blobs(&mut store);
    });
    outcome?;
    let commits = usize::try_from(COMMITS)?;
    let retained = usize::try_from(observed.bytes_current)?;
    let per_commit = retained.checked_div(commits).ok_or("no commits")?;
    assert!(
        per_commit <= MAIN_RETAINED_PER_COMMIT,
        "retained {retained} bytes over {commits} one-chunk commits, \
         {per_commit} per commit, above main's {MAIN_RETAINED_PER_COMMIT}"
    );
    Ok(())
}

/// Commits `COMMITS` distinct four-byte blobs, each one chunk.
fn commit_distinct_one_chunk_blobs(store: &mut ReferenceStore) -> Result<(), Box<dyn Error>> {
    for counter in 0..COMMITS {
        let bytes = counter.to_le_bytes();
        let _published = store
            .stage(&mut Cursor::new(bytes), LayoutEntryLimit::MAXIMUM)?
            .commit(store)?;
    }
    Ok(())
}
