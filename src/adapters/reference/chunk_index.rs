//! The reference store's committed chunk index and staged chunk sets.
//!
//! This module owns the mapping from [`ChunkId`] to the exact chunk bytes a
//! [`super::ReferenceStore`] holds, and the set of new chunks one staging
//! owns. Both are trees of individually boxed nodes
//! ([`OrderedNodeTree`]). Staging allocates one node per new unique chunk;
//! commit moves those nodes into the store's index without allocating, so
//! the store never holds a second copy of the per-unique-chunk index.
//! Lookups are O(log N) in the stored chunk count. `rationale.md` beside
//! this file records the choice and its measured costs.
//!
//! Invariant: an identity appears in the index at most once. Commit drops
//! every staged node whose identity the store already holds, after
//! validation compared their bytes equal.

use crate::ChunkId;

use super::ordered_node_tree::OrderedNodeTree;
#[cfg(test)]
use super::ordered_node_tree::TreeNode;

/// New unique chunks owned by one staging, keyed by identity.
pub(super) type StagedChunks = OrderedNodeTree<ChunkId, Box<[u8]>>;

/// Committed chunk bytes by identity.
pub(super) struct ReferenceChunkIndex {
    chunks: OrderedNodeTree<ChunkId, Box<[u8]>>,
}

impl ReferenceChunkIndex {
    /// Constructs an empty index without allocating.
    pub(super) const fn new() -> Self {
        Self {
            chunks: OrderedNodeTree::new(),
        }
    }

    /// Returns the committed bytes for `identity`, if held.
    pub(super) fn get(&self, identity: &ChunkId) -> Option<&[u8]> {
        self.chunks.get(identity).map(Box::as_ref)
    }

    /// Returns whether `identity` is held.
    pub(super) fn contains(&self, identity: &ChunkId) -> bool {
        self.chunks.contains_key(identity)
    }

    /// Moves every staged node whose identity is absent into the index and
    /// drops the rest. Allocates nothing.
    ///
    /// The caller has validated that every staged identity already held
    /// names the same bytes, so dropping those nodes only frees memory.
    pub(super) fn adopt(&mut self, staged: StagedChunks) {
        self.chunks.absorb_absent(staged);
    }
}

/// Private-state access for corruption, lookup and operation-count laws.
#[cfg(test)]
impl ReferenceChunkIndex {
    pub(super) const fn len(&self) -> usize {
        self.chunks.len()
    }

    pub(super) const fn tree(&self) -> &OrderedNodeTree<ChunkId, Box<[u8]>> {
        &self.chunks
    }

    /// Replaces the bytes held for `identity`, or inserts them.
    pub(super) fn insert(&mut self, identity: ChunkId, bytes: Box<[u8]>) {
        if let Some(held) = self.chunks.get_mut(&identity) {
            *held = bytes;
            return;
        }
        drop(self.chunks.insert_node(TreeNode::boxed(identity, bytes)));
    }

    pub(super) fn get_mut(&mut self, identity: &ChunkId) -> Option<&mut Box<[u8]>> {
        self.chunks.get_mut(identity)
    }

    pub(super) fn remove(&mut self, identity: &ChunkId) -> Option<Box<[u8]>> {
        self.chunks.remove(identity)
    }

    pub(super) fn retain(&mut self, keep: impl FnMut(&ChunkId, &mut Box<[u8]>) -> bool) {
        self.chunks.retain(keep);
    }
}

#[cfg(test)]
#[path = "chunk_index_tests.rs"]
mod tests;
