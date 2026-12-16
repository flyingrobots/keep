//! Private-state laws for moving staged chunk nodes into the index at commit.
//!
//! Oracle (class 3, invariant): a commit publishes exactly the staged
//! chunks, each identity is held once, and a refused commit
//! leaves the index as it was. Expected identities come from the admitted
//! layout and from `ChunkId::hash_bytes`, never from the index under test.

use std::collections::BTreeSet;
use std::error::Error;
use std::io::Cursor;

use crate::{ChunkId, LayoutEntryLimit, PublishError, ReferenceStore, ReferenceStoreCapacity};

use super::super::ordered_node_tree::TreeNode;
use super::{ReferenceChunkIndex, StagedChunks};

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
fn a_commit_publishes_exactly_the_staged_chunks() -> Result<(), Box<dyn Error>> {
    let source = deterministic_bytes(1_048_576);
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(CAPACITY));
    let staged = store.stage(&mut Cursor::new(&source), LayoutEntryLimit::MAXIMUM)?;
    let expected: BTreeSet<ChunkId> = staged
        .layout()
        .entry_view()
        .iter()
        .map(crate::LayoutEntry::chunk_id)
        .collect();
    assert!(expected.len() > 1, "the fixture must span several chunks");
    assert_eq!(staged.pending_chunk_count(), expected.len());

    let _published = staged.commit(&mut store)?;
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
fn committing_chunks_the_store_already_holds_adds_no_entry() -> Result<(), Box<dyn Error>> {
    let source = b"two stagings from one empty store both carry this chunk";
    let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(CAPACITY));
    let first = store.stage(&mut Cursor::new(source), LayoutEntryLimit::MAXIMUM)?;
    let second = store.stage(&mut Cursor::new(source), LayoutEntryLimit::MAXIMUM)?;
    assert_eq!(second.pending_chunk_count(), 1);
    let first_published = first.commit(&mut store)?;

    let second_published = second.commit(&mut store)?;

    assert_eq!(second_published, first_published);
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
fn an_index_of_200_000_chunks_drops_without_exhausting_the_stack() -> Result<(), Box<dyn Error>> {
    let chunks = 200_000_u32;
    let mut staged = StagedChunks::new();
    for counter in 0..chunks {
        let bytes = counter.to_le_bytes();
        let identity = ChunkId::hash_bytes(&bytes)?;
        assert!(
            staged
                .insert_node(TreeNode::boxed(identity, Box::from(bytes.as_slice())))
                .is_none()
        );
    }
    let mut index = ReferenceChunkIndex::new();
    index.adopt(staged);
    assert_eq!(index.len(), usize::try_from(chunks)?);

    drop(index);
    Ok(())
}
