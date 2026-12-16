//! Many one-chunk commits into one reference store.
//!
//! The workload of flyingrobots/keep#459: 100,000 distinct four-byte blobs,
//! each staged and committed into the same `ReferenceStore`, so the cost of
//! every chunk-index and blob-index lookup as the store grows is part of the
//! measurement. One sample of one iteration: the workload is long, and its
//! growth with the commit count, not its noise, is what this measures. Run
//! it in release (`cargo bench --bench reference_commits`) against `main`
//! in the same session on the same machine.

use std::error::Error;
use std::io::Cursor;

use keep::{LayoutEntryLimit, ReferenceStore, ReferenceStoreCapacity};

const COMMITS: u32 = 100_000;

fn main() {
    divan::main();
}

fn commit_distinct_one_chunk_blobs() -> Result<ReferenceStore, Box<dyn Error>> {
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(16 * 1_048_576));
    for counter in 0..COMMITS {
        let bytes = counter.to_le_bytes();
        let _published = store
            .stage(&mut Cursor::new(bytes), LayoutEntryLimit::MAXIMUM)?
            .commit(&mut store)?;
    }
    Ok(store)
}

/// Returns the store, so divan drops it outside the timed region; a failed
/// commit is returned as an error instead of a timing.
#[divan::bench(sample_count = 1, sample_size = 1)]
fn one_hundred_thousand_one_chunk_commits() -> Result<ReferenceStore, String> {
    commit_distinct_one_chunk_blobs().map_err(|error| error.to_string())
}
