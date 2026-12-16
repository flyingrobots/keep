//! An ordered map of individually boxed nodes, kept balanced as an AVL tree.
//!
//! This module owns the one structure the reference store's indexes need:
//! a map whose entries live in their own heap nodes, so a whole node can
//! move from one tree into another without allocating. Staging builds its
//! chunk map from these nodes; commit moves them into the store's index.
//!
//! Invariants: keys are unique; every node's height is one more than its
//! taller child's; sibling heights differ by at most one. An AVL tree of N
//! nodes is at most about 1.44 · log2(N + 2) high, so every descent visits
//! at most that many nodes. Insertion recurses once per level, so its depth
//! is that bound too. Dismantling (drop, moving every node out) is
//! iterative and allocates nothing. `rationale.md` beside this file records
//! why this structure was chosen and what it costs.

use std::cmp::Ordering;

#[cfg(test)]
use std::cell::Cell;

type Link<K, V> = Option<Box<TreeNode<K, V>>>;

/// One entry and its two subtrees.
pub(super) struct TreeNode<K, V> {
    key: K,
    value: V,
    left: Link<K, V>,
    right: Link<K, V>,
    height: u8,
}

impl<K, V> TreeNode<K, V> {
    /// Allocates one detached node.
    pub(super) fn boxed(key: K, value: V) -> Box<Self> {
        Box::new(Self {
            key,
            value,
            left: None,
            right: None,
            height: 1,
        })
    }
}

/// An ordered map of boxed nodes. Lookups are O(log N).
pub(super) struct OrderedNodeTree<K, V> {
    root: Link<K, V>,
    len: usize,
    #[cfg(test)]
    probes: Cell<ProbeLog>,
}

/// Node visits observed by lookups, for operation-count laws only.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ProbeLog {
    pub(super) descents: usize,
    pub(super) deepest: usize,
    pub(super) visits: usize,
}

impl<K: Ord, V> OrderedNodeTree<K, V> {
    /// Constructs an empty tree without allocating.
    pub(super) const fn new() -> Self {
        Self {
            root: None,
            len: 0,
            #[cfg(test)]
            probes: Cell::new(ProbeLog {
                descents: 0,
                deepest: 0,
                visits: 0,
            }),
        }
    }

    pub(super) const fn len(&self) -> usize {
        self.len
    }

    pub(super) fn get(&self, key: &K) -> Option<&V> {
        self.find(|probe| key.cmp(probe)).map(|node| &node.value)
    }

    pub(super) fn contains_key(&self, key: &K) -> bool {
        self.get(key).is_some()
    }

    /// Returns the smallest key for which `reached` holds.
    ///
    /// `reached` must be monotone over the key order: false for a prefix of
    /// the keys and true for the rest. One descent.
    pub(super) fn first_reached(&self, reached: impl Fn(&K) -> bool) -> Option<&K> {
        let mut found = None;
        let mut visits = 0_usize;
        let mut next = self.root.as_deref();
        while let Some(node) = next {
            visits = visits.saturating_add(1);
            if reached(&node.key) {
                found = Some(&node.key);
                next = node.left.as_deref();
            } else {
                next = node.right.as_deref();
            }
        }
        self.record(visits);
        found
    }

    /// Inserts a detached node, or hands it back if its key is present.
    pub(super) fn insert_node(&mut self, node: Box<TreeNode<K, V>>) -> Option<Box<TreeNode<K, V>>> {
        let mut visits = 0_usize;
        let rejected = insert_into(&mut self.root, node, &mut visits);
        self.record(visits);
        if rejected.is_none() {
            self.len = self.len.saturating_add(1);
        }
        rejected
    }

    /// Moves every node of `other` whose key is absent here into this tree
    /// and drops the rest. Allocates nothing.
    pub(super) fn absorb_absent(&mut self, mut other: Self) {
        while let Some(node) = other.detach_any() {
            drop(self.insert_node(node));
        }
    }

    /// Visits every entry in ascending key order, stopping at the first
    /// error. Recursion depth is the tree height.
    pub(super) fn try_for_each<E>(
        &self,
        mut visit: impl FnMut(&K, &V) -> Result<(), E>,
    ) -> Result<(), E> {
        visit_in_order(self.root.as_deref(), &mut visit)
    }

    fn find(&self, direction: impl Fn(&K) -> Ordering) -> Option<&TreeNode<K, V>> {
        let mut visits = 0_usize;
        let mut next = self.root.as_deref();
        let mut found = None;
        while let Some(node) = next {
            visits = visits.saturating_add(1);
            match direction(&node.key) {
                Ordering::Less => next = node.left.as_deref(),
                Ordering::Greater => next = node.right.as_deref(),
                Ordering::Equal => {
                    found = Some(node);
                    next = None;
                }
            }
        }
        self.record(visits);
        found
    }
}

impl<K, V> OrderedNodeTree<K, V> {
    /// Detaches some node without allocating, leaving the rest unbalanced.
    ///
    /// Only consuming operations call this: each right rotation moves one
    /// node off the root's left spine, so detaching all N nodes takes O(N)
    /// steps in total and no recursion.
    fn detach_any(&mut self) -> Option<Box<TreeNode<K, V>>> {
        loop {
            let mut root = self.root.take()?;
            if let Some(mut left) = root.left.take() {
                root.left = left.right.take();
                left.right = Some(root);
                self.root = Some(left);
                continue;
            }
            self.root = root.right.take();
            self.len = self.len.saturating_sub(1);
            root.height = 1;
            return Some(root);
        }
    }

    #[cfg(test)]
    fn record(&self, visits: usize) {
        let mut log = self.probes.get();
        log.descents = log.descents.saturating_add(1);
        log.deepest = log.deepest.max(visits);
        log.visits = log.visits.saturating_add(visits);
        self.probes.set(log);
    }

    #[cfg(not(test))]
    #[expect(
        clippy::unused_self,
        reason = "the test build records visits here; release builds record nothing"
    )]
    const fn record(&self, _visits: usize) {}
}

impl<K, V> Drop for OrderedNodeTree<K, V> {
    fn drop(&mut self) {
        while self.detach_any().is_some() {}
    }
}

fn insert_into<K: Ord, V>(
    slot: &mut Link<K, V>,
    node: Box<TreeNode<K, V>>,
    visits: &mut usize,
) -> Option<Box<TreeNode<K, V>>> {
    let Some(current) = slot.as_deref_mut() else {
        *slot = Some(node);
        return None;
    };
    *visits = visits.saturating_add(1);
    let rejected = match node.key.cmp(&current.key) {
        Ordering::Less => insert_into(&mut current.left, node, visits),
        Ordering::Greater => insert_into(&mut current.right, node, visits),
        Ordering::Equal => return Some(node),
    };
    if rejected.is_none()
        && let Some(subtree) = slot.as_mut()
    {
        rebalance(subtree);
    }
    rejected
}

fn height<K, V>(link: &Link<K, V>) -> u8 {
    link.as_ref().map_or(0, |node| node.height)
}

fn update_height<K, V>(node: &mut TreeNode<K, V>) {
    node.height = height(&node.left)
        .max(height(&node.right))
        .saturating_add(1);
}

/// Rotates `root` right in place: its left child becomes the subtree root.
fn rotate_right<K, V>(root: &mut Box<TreeNode<K, V>>) {
    let Some(mut pivot) = root.left.take() else {
        return;
    };
    root.left = pivot.right.take();
    update_height(root);
    std::mem::swap(root, &mut pivot);
    root.right = Some(pivot);
    update_height(root);
}

/// Rotates `root` left in place: its right child becomes the subtree root.
fn rotate_left<K, V>(root: &mut Box<TreeNode<K, V>>) {
    let Some(mut pivot) = root.right.take() else {
        return;
    };
    root.right = pivot.left.take();
    update_height(root);
    std::mem::swap(root, &mut pivot);
    root.left = Some(pivot);
    update_height(root);
}

/// Restores the AVL balance of a subtree whose child grew by one level.
fn rebalance<K, V>(node: &mut Box<TreeNode<K, V>>) {
    update_height(node);
    let left = height(&node.left);
    let right = height(&node.right);
    if left > right.saturating_add(1) {
        if let Some(child) = node.left.as_mut()
            && height(&child.right) > height(&child.left)
        {
            rotate_left(child);
        }
        rotate_right(node);
    } else if right > left.saturating_add(1) {
        if let Some(child) = node.right.as_mut()
            && height(&child.left) > height(&child.right)
        {
            rotate_right(child);
        }
        rotate_left(node);
    }
}

fn visit_in_order<K, V, E>(
    node: Option<&TreeNode<K, V>>,
    visit: &mut impl FnMut(&K, &V) -> Result<(), E>,
) -> Result<(), E> {
    let Some(node) = node else {
        return Ok(());
    };
    visit_in_order(node.left.as_deref(), visit)?;
    visit(&node.key, &node.value)?;
    visit_in_order(node.right.as_deref(), visit)
}

/// Private-state access for corruption and operation-count laws only.
#[cfg(test)]
impl<K: Ord, V> OrderedNodeTree<K, V> {
    /// Returns and clears the visits recorded since the last call.
    pub(super) fn take_probes(&self) -> ProbeLog {
        self.probes.take()
    }

    pub(super) fn height(&self) -> u8 {
        height(&self.root)
    }

    pub(super) fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let mut next = self.root.as_deref_mut();
        while let Some(node) = next {
            match key.cmp(&node.key) {
                Ordering::Less => next = node.left.as_deref_mut(),
                Ordering::Greater => next = node.right.as_deref_mut(),
                Ordering::Equal => return Some(&mut node.value),
            }
        }
        None
    }

    /// Keeps only the entries for which `keep` holds, by rebuilding.
    pub(super) fn retain(&mut self, mut keep: impl FnMut(&K, &mut V) -> bool) {
        let mut old = Self::new();
        old.root = self.root.take();
        old.len = std::mem::take(&mut self.len);
        while let Some(mut node) = old.detach_any() {
            if keep(&node.key, &mut node.value) {
                drop(self.insert_node(node));
            }
        }
    }

    pub(super) fn remove(&mut self, key: &K) -> Option<V> {
        let mut removed = None;
        let mut old = Self::new();
        old.root = self.root.take();
        old.len = std::mem::take(&mut self.len);
        while let Some(node) = old.detach_any() {
            if node.key.cmp(key) == Ordering::Equal {
                removed = Some(node.value);
            } else {
                drop(self.insert_node(node));
            }
        }
        removed
    }
}

#[cfg(test)]
#[path = "ordered_node_tree_tests.rs"]
mod tests;
