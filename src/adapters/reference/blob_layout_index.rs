//! The reference store's relation between blobs and the layouts that
//! reconstruct them.
//!
//! This module owns the committed (blob, layout) pairs, indexed both ways:
//! by blob, to answer whether a blob is present and which layout reads it,
//! and by layout, to find a blob other than the expected one that names a
//! layout (the misindex refusal). Each direction is a tree of boxed nodes,
//! so every lookup is one or two O(log B) descents for B pairs. Before #459
//! the misindex check scanned every blob on each commit.
//!
//! Invariant: the two directions hold exactly the same pairs. The only
//! mutations insert or remove a pair in both at once.

use crate::{BlobId, LayoutId};

use super::ordered_node_tree::{OrderedNodeTree, TreeNode};

/// Committed (blob, layout) pairs, indexed by blob and by layout.
pub(super) struct BlobLayoutIndex {
    by_blob: OrderedNodeTree<(BlobId, LayoutId), ()>,
    by_layout: OrderedNodeTree<(LayoutId, BlobId), ()>,
}

impl BlobLayoutIndex {
    /// Constructs an empty index without allocating.
    pub(super) const fn new() -> Self {
        Self {
            by_blob: OrderedNodeTree::new(),
            by_layout: OrderedNodeTree::new(),
        }
    }

    /// Returns the smallest layout committed for `target`. One descent.
    pub(super) fn first_layout(&self, target: BlobId) -> Option<LayoutId> {
        self.by_blob
            .first_reached(|(blob, _layout)| *blob >= target)
            .filter(|(blob, _layout)| *blob == target)
            .map(|(_blob, layout)| *layout)
    }

    /// Returns whether `layout` is committed for `target`. One descent.
    pub(super) fn contains(&self, target: BlobId, layout: LayoutId) -> bool {
        self.by_blob.contains_key(&(target, layout))
    }

    /// Returns the smallest blob other than `expected` that names `layout`.
    /// At most two descents.
    pub(super) fn first_other_blob(&self, layout: LayoutId, expected: BlobId) -> Option<BlobId> {
        let (first_layout, first_blob) = *self
            .by_layout
            .first_reached(|(held, _blob)| *held >= layout)?;
        if first_layout != layout {
            return None;
        }
        if first_blob != expected {
            return Some(first_blob);
        }
        self.by_layout
            .first_reached(|pair| *pair > (layout, expected))
            .filter(|(held, _blob)| *held == layout)
            .map(|(_layout, blob)| *blob)
    }

    /// Commits the pair, allocating one node in each direction if it is new.
    pub(super) fn insert(&mut self, target: BlobId, layout: LayoutId) {
        if self.contains(target, layout) {
            return;
        }
        drop(
            self.by_blob
                .insert_node(TreeNode::boxed((target, layout), ())),
        );
        drop(
            self.by_layout
                .insert_node(TreeNode::boxed((layout, target), ())),
        );
    }
}

/// Private-state access for corruption and operation-count laws only.
#[cfg(test)]
impl BlobLayoutIndex {
    pub(super) fn remove(&mut self, target: BlobId, layout: LayoutId) -> bool {
        let removed = self.by_blob.remove(&(target, layout)).is_some();
        let mirrored = self.by_layout.remove(&(layout, target)).is_some();
        removed && mirrored
    }

    pub(super) const fn by_blob(&self) -> &OrderedNodeTree<(BlobId, LayoutId), ()> {
        &self.by_blob
    }

    pub(super) const fn by_layout(&self) -> &OrderedNodeTree<(LayoutId, BlobId), ()> {
        &self.by_layout
    }
}
