//! Operation-count laws for the reference store's chunk and blob lookups.
//!
//! Oracle (class 1, specified): the acceptance of flyingrobots/keep#459.
//! Every chunk-index descent (staging, deduplication, validation, commit
//! insertion and reads) visits at most `c · ceil(log2(N + 1))` nodes for N
//! stored chunks, with c = 3/2, and the blob lookup that replaced
//! `first_other_index`'s scan visits at most `c · ceil(log2(B + 1))` nodes
//! for B stored blobs, with c = 3 (two descents of at most 3/2 each). An
//! AVL tree of N nodes is at most 1.4405 · log2(N + 2) − 0.3277 high, which
//! is within 3/2 · ceil(log2(N + 1)) for every N; an unbalanced tree of
//! hashed keys typically grows past it. The bound depends on N alone and is
//! checked after every one of 10,000 one-chunk commits, so it cannot depend
//! on how many commits produced the N chunks. Node visits are counted by the
//! tree itself in test builds; nothing here reads a clock.

use std::error::Error;
use std::io::Cursor;

use crate::{BlobId, LayoutEntryLimit, ReferenceStore, ReferenceStoreCapacity};

const COMMITS: u32 = 10_000;

/// `ceil(log2(count + 1))`: the number of bits in `count`.
fn ceil_log2_plus_one(count: usize) -> usize {
    usize::try_from(usize::BITS.saturating_sub(count.leading_zeros())).unwrap_or(usize::MAX)
}

/// Whether `visits ≤ (numerator / 2) · ceil(log2(count + 1))`.
fn within(visits: usize, numerator: usize, count: usize) -> bool {
    visits.saturating_mul(2) <= numerator.saturating_mul(ceil_log2_plus_one(count))
}

fn commit_counter(store: &mut ReferenceStore, counter: u32) -> Result<BlobId, Box<dyn Error>> {
    let bytes = counter.to_le_bytes();
    let published = store
        .stage(&mut Cursor::new(bytes), LayoutEntryLimit::MAXIMUM)?
        .commit(store)?;
    Ok(published.target())
}

/// Re-stages an earlier blob (a deduplicating hit), commits it again
/// (validation over held state) and reads it back.
fn revisit(store: &mut ReferenceStore, counter: u32) -> Result<(), Box<dyn Error>> {
    let target = commit_counter(store, counter)?;
    let mut output = Vec::new();
    let _receipt = store.reconstruct(target, &mut output)?;
    assert_eq!(output, counter.to_le_bytes());
    Ok(())
}

#[test]
fn every_chunk_lookup_visits_at_most_three_halves_ceil_log2_of_stored_chunks_plus_one()
-> Result<(), Box<dyn Error>> {
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(1_048_576));
    let mut over_bound = Vec::new();
    let mut descents = 0_usize;
    for counter in 0..COMMITS {
        let _target = commit_counter(&mut store, counter)?;
        if counter % 97 == 0 {
            revisit(&mut store, counter >> 1)?;
        }
        let stored = store.chunks.len();
        let probes = store.chunks.tree().take_probes();
        descents = descents.saturating_add(probes.descents);
        if !within(probes.deepest, 3, stored) {
            over_bound.push((counter, stored, probes.deepest));
        }
    }
    assert_eq!(store.chunks.len(), usize::try_from(COMMITS)?);
    assert!(descents > usize::try_from(COMMITS)?, "{descents} descents");
    assert_eq!(over_bound, [], "(commit, stored chunks, deepest descent)");
    Ok(())
}

#[test]
fn the_blob_lookup_visits_at_most_three_ceil_log2_of_stored_blobs_plus_one()
-> Result<(), Box<dyn Error>> {
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(1_048_576));
    let mut over_bound = Vec::new();
    for counter in 0..COMMITS {
        let target = commit_counter(&mut store, counter)?;
        let blobs = usize::try_from(counter)?.saturating_add(1);
        let layout = store
            .first_layout_id(target)
            .ok_or("a committed blob has no layout")?;
        let _cleared = store.blob_layouts.by_layout().take_probes();
        let _cleared_too = store.blob_layouts.by_blob().take_probes();

        let other = store.first_other_index(layout, target);
        let present = store.contains_blob(target);

        assert_eq!((other, present), (None, true));
        let misindex = store.blob_layouts.by_layout().take_probes();
        let presence = store.blob_layouts.by_blob().take_probes();
        if !within(misindex.visits, 6, blobs) || !within(presence.visits, 3, blobs) {
            over_bound.push((counter, blobs, misindex.visits, presence.visits));
        }
    }
    assert_eq!(
        over_bound,
        [],
        "(commit, stored blobs, misindex visits, presence visits)"
    );
    Ok(())
}
