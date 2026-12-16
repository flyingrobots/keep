//! Private-state laws for adopting staged chunk maps at commit.
//!
//! Oracle (class 3, invariant): a commit publishes exactly the staged
//! chunks, each identity is held by one generation, and a refused commit
//! leaves the index as it was. Expected identities come from the admitted
//! layout and from `ChunkId::hash_bytes`, never from the index under test.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::io::Cursor;

use crate::{ChunkId, LayoutEntryLimit, PublishError, ReferenceStore, ReferenceStoreCapacity};

use super::ReferenceChunkIndex;

const CAPACITY: usize = 4 * 1_048_576;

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

#[test]
fn a_commit_publishes_exactly_the_staged_chunks_as_one_generation() -> Result<(), Box<dyn Error>> {
    let source = deterministic_bytes(1_048_576);
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(CAPACITY));
    let staged = store.stage(&mut Cursor::new(&source), LayoutEntryLimit::MAXIMUM)?;
    let expected: BTreeSet<ChunkId> = staged
        .layout()
        .entries()
        .iter()
        .map(|entry| entry.chunk_id())
        .collect();
    assert!(expected.len() > 1, "the fixture must span several chunks");
    assert_eq!(staged.pending_chunk_count(), expected.len());

    let _published = staged.commit(&mut store)?;

    assert_eq!(store.chunks.generation_count(), 1);
    assert_eq!(store.chunks.len(), expected.len());
    for identity in &expected {
        let bytes = store
            .chunks
            .get(identity)
            .ok_or("a staged chunk is absent")?;
        assert_eq!(ChunkId::hash_bytes(bytes)?, *identity);
    }
    assert_eq!(store.materialized_bytes, source.len());
    Ok(())
}

#[test]
fn committing_chunks_the_store_already_holds_adds_no_generation() -> Result<(), Box<dyn Error>> {
    let source = b"two stagings from one empty store both carry this chunk";
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(CAPACITY));
    let first = store.stage(&mut Cursor::new(source), LayoutEntryLimit::MAXIMUM)?;
    let second = store.stage(&mut Cursor::new(source), LayoutEntryLimit::MAXIMUM)?;
    assert_eq!(second.pending_chunk_count(), 1);
    let first_published = first.commit(&mut store)?;

    let second_published = second.commit(&mut store)?;

    assert_eq!(second_published, first_published);
    assert_eq!(store.chunks.generation_count(), 1);
    assert_eq!(store.chunks.len(), 1);
    assert_eq!(store.materialized_bytes, source.len());
    Ok(())
}

#[test]
fn a_conflicting_chunk_refuses_the_commit_and_leaves_the_index_unchanged()
-> Result<(), Box<dyn Error>> {
    let source = b"the staged bytes named by this chunk identity";
    let conflicting = b"other bytes the destination holds under that identity";
    let identity = ChunkId::hash_bytes(source)?;
    let origin = ReferenceStore::new(ReferenceStoreCapacity::new(CAPACITY));
    let staged = origin.stage(&mut Cursor::new(source), LayoutEntryLimit::MAXIMUM)?;
    let target = staged.target();
    let mut destination = ReferenceStore::new(ReferenceStoreCapacity::new(CAPACITY));
    let resident = b"an unrelated committed blob";
    let _resident = destination
        .stage(&mut Cursor::new(resident), LayoutEntryLimit::MAXIMUM)?
        .commit(&mut destination)?;
    destination
        .chunks
        .insert(identity, conflicting.to_vec().into_boxed_slice());

    let error = staged
        .commit(&mut destination)
        .err()
        .ok_or("a conflicting chunk was published")?;

    assert!(matches!(
        error,
        PublishError::ConflictingChunk { identity: observed } if observed == identity
    ));
    assert_eq!(destination.chunks.generation_count(), 2);
    assert_eq!(destination.chunks.len(), 2);
    assert_eq!(
        destination.chunks.get(&identity),
        Some(conflicting.as_slice())
    );
    assert_eq!(destination.materialized_bytes, resident.len());
    assert!(!destination.contains_blob(target));
    Ok(())
}

#[test]
fn an_index_of_many_generations_drops_without_exhausting_the_stack() -> Result<(), Box<dyn Error>> {
    let generations = 200_000_u32;
    let mut index = ReferenceChunkIndex::new();
    for counter in 0..generations {
        let bytes = counter.to_le_bytes();
        let identity = ChunkId::hash_bytes(&bytes)?;
        index.adopt(BTreeMap::from([(identity, Box::from(bytes.as_slice()))]));
    }
    assert_eq!(index.generation_count(), usize::try_from(generations)?);

    drop(index);
    Ok(())
}
