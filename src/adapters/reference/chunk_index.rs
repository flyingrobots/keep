//! The reference store's committed chunk index.
//!
//! This module owns the mapping from [`ChunkId`] to the exact chunk bytes a
//! [`super::ReferenceStore`] holds. It is a singly linked list of
//! generations, newest first; each generation is one staged chunk map that a
//! commit adopted whole. Adoption links the map in without rebuilding it, so
//! a commit allocates one generation box and never a second copy of the
//! per-unique-chunk index. The reasoning, the lookup cost and what is left
//! out are recorded in `rationale.md` beside this file.
//!
//! Invariant: an identity appears in at most one generation. `publish`
//! removes from the staged map every identity the store already holds, after
//! validation has compared their bytes equal, before adopting it.

use std::collections::BTreeMap;

use crate::ChunkId;

/// One adopted staged chunk map and the generations committed before it.
struct ChunkGeneration {
    chunks: BTreeMap<ChunkId, Box<[u8]>>,
    older: Option<Box<Self>>,
}

/// Committed chunk bytes by identity, as adopted generations.
///
/// Lookups walk the generations newest first, so they cost O(G log n) for G
/// generations of at most n chunks. Every walk is iterative, including drop,
/// so the generation count cannot exhaust the stack.
pub(super) struct ReferenceChunkIndex {
    newest: Option<Box<ChunkGeneration>>,
}

impl ReferenceChunkIndex {
    /// Constructs an empty index without allocating.
    pub(super) const fn new() -> Self {
        Self { newest: None }
    }

    /// Returns the committed bytes for `identity`, if any generation holds it.
    pub(super) fn get(&self, identity: &ChunkId) -> Option<&[u8]> {
        self.generations()
            .find_map(|chunks| chunks.get(identity))
            .map(Box::as_ref)
    }

    /// Returns whether any generation holds `identity`.
    pub(super) fn contains(&self, identity: &ChunkId) -> bool {
        self.generations()
            .any(|chunks| chunks.contains_key(identity))
    }

    /// Links `chunks` in as the newest generation without copying its nodes.
    ///
    /// The caller guarantees that no identity in `chunks` is already held.
    /// An empty map is dropped instead of adopted, so a commit that brings no
    /// new chunk adds no generation and allocates nothing here.
    pub(super) fn adopt(&mut self, chunks: BTreeMap<ChunkId, Box<[u8]>>) {
        if chunks.is_empty() {
            return;
        }
        let older = self.newest.take();
        self.newest = Some(Box::new(ChunkGeneration { chunks, older }));
    }

    fn generations(&self) -> impl Iterator<Item = &BTreeMap<ChunkId, Box<[u8]>>> {
        let mut next = self.newest.as_deref();
        std::iter::from_fn(move || {
            let generation = next?;
            next = generation.older.as_deref();
            Some(&generation.chunks)
        })
    }
}

impl Drop for ReferenceChunkIndex {
    fn drop(&mut self) {
        let mut next = self.newest.take();
        while let Some(mut generation) = next {
            next = generation.older.take();
        }
    }
}

/// Private-state access for corruption and lookup laws only.
#[cfg(test)]
impl ReferenceChunkIndex {
    pub(super) fn len(&self) -> usize {
        self.generations().map(BTreeMap::len).sum()
    }

    pub(super) fn generation_count(&self) -> usize {
        self.generations().count()
    }

    /// Replaces the bytes held for `identity`, or adopts them alone.
    pub(super) fn insert(&mut self, identity: ChunkId, bytes: Box<[u8]>) {
        if let Some(held) = self.get_mut(&identity) {
            *held = bytes;
            return;
        }
        self.adopt(BTreeMap::from([(identity, bytes)]));
    }

    pub(super) fn get_mut(&mut self, identity: &ChunkId) -> Option<&mut Box<[u8]>> {
        let mut next = self.newest.as_deref_mut();
        while let Some(generation) = next {
            if generation.chunks.contains_key(identity) {
                return generation.chunks.get_mut(identity);
            }
            next = generation.older.as_deref_mut();
        }
        None
    }

    pub(super) fn remove(&mut self, identity: &ChunkId) -> Option<Box<[u8]>> {
        let mut next = self.newest.as_deref_mut();
        while let Some(generation) = next {
            if let Some(bytes) = generation.chunks.remove(identity) {
                return Some(bytes);
            }
            next = generation.older.as_deref_mut();
        }
        None
    }

    pub(super) fn retain(&mut self, mut keep: impl FnMut(&ChunkId, &mut Box<[u8]>) -> bool) {
        let mut next = self.newest.as_deref_mut();
        while let Some(generation) = next {
            generation.chunks.retain(&mut keep);
            next = generation.older.as_deref_mut();
        }
    }
}

#[cfg(test)]
#[path = "chunk_index_tests.rs"]
mod tests;
