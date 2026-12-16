//! Private-state access to the ordered node tree for corruption and
//! operation-count laws only. This module owns no production behaviour: it
//! lets tests read visit counts and rebuild a tree without a deletion
//! algorithm that no production path needs.

use std::cmp::Ordering;

use super::{OrderedNodeTree, ProbeLog, height};

impl<K: Ord, V> OrderedNodeTree<K, V> {
    /// Returns and clears the visits recorded since the last call.
    pub(in crate::adapters::reference) fn take_probes(&self) -> ProbeLog {
        self.probes.take()
    }

    pub(in crate::adapters::reference) fn height(&self) -> u8 {
        height(&self.root)
    }

    pub(in crate::adapters::reference) fn get_mut(&mut self, key: &K) -> Option<&mut V> {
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
    pub(in crate::adapters::reference) fn retain(
        &mut self,
        mut keep: impl FnMut(&K, &mut V) -> bool,
    ) {
        let mut old = Self::new();
        old.root = self.root.take();
        old.len = std::mem::take(&mut self.len);
        while let Some(mut node) = old.detach_any() {
            if keep(&node.key, &mut node.value) {
                drop(self.insert_node(node));
            }
        }
    }

    pub(in crate::adapters::reference) fn remove(&mut self, key: &K) -> Option<V> {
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
