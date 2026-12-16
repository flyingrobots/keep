//! Laws for the ordered tree of boxed nodes.
//!
//! Oracle (class 3, invariant): the AVL definition (unique ordered keys,
//! stored heights exact, sibling heights within one) checked node by node
//! by an independent recursive walk, and the ascending key sequence the
//! inputs define.

use super::{Link, OrderedNodeTree, TreeNode};

/// Checks every node's order, height and balance; returns the true height.
fn checked_height(link: &Link<u32, u32>, low: Option<u32>, high: Option<u32>) -> Option<u8> {
    let Some(node) = link.as_deref() else {
        return Some(0);
    };
    let ordered = low.is_none_or(|low| node.key > low) && high.is_none_or(|high| node.key < high);
    let left = checked_height(&node.left, low, Some(node.key))?;
    let right = checked_height(&node.right, Some(node.key), high)?;
    let balanced = left.abs_diff(right) <= 1;
    let actual = left.max(right).checked_add(1)?;
    (ordered && balanced && node.height == actual).then_some(actual)
}

fn in_order(tree: &OrderedNodeTree<u32, u32>) -> Vec<u32> {
    let mut keys = Vec::new();
    let visited: Result<(), ()> = tree.try_for_each(|key, _value| {
        keys.push(*key);
        Ok(())
    });
    assert_eq!(visited, Ok(()));
    keys
}

fn tree_of(keys: impl IntoIterator<Item = u32>) -> OrderedNodeTree<u32, u32> {
    let mut tree = OrderedNodeTree::new();
    for key in keys {
        assert!(tree.insert_node(TreeNode::boxed(key, key)).is_none());
    }
    tree
}

#[test]
fn ascending_insertion_keeps_every_node_avl_balanced() {
    let tree = tree_of(0..10_000);

    assert!(checked_height(&tree.root, None, None).is_some());
    // An AVL tree of 10,000 nodes is at most 1.44 · log2(10,002) ≈ 19 high;
    // an unbalanced tree built from ascending keys would be 10,000 high.
    assert!(tree.height() <= 19, "height {}", tree.height());
    assert_eq!(in_order(&tree), (0..10_000).collect::<Vec<_>>());
    assert_eq!(tree.len(), 10_000);
}

#[test]
fn a_present_key_hands_the_inserted_node_back_and_keeps_the_held_value() {
    let mut tree = tree_of([7, 3, 11]);

    let rejected = tree.insert_node(TreeNode::boxed(3, 99));

    assert_eq!(rejected.map(|node| (node.key, node.value)), Some((3, 99)));
    assert_eq!(tree.get(&3), Some(&3));
    assert_eq!(tree.len(), 3);
}

#[test]
fn absorbing_moves_absent_nodes_and_drops_the_ones_already_held() {
    let mut held = tree_of([2, 4, 6]);
    let mut incoming = OrderedNodeTree::new();
    for key in [1_u32, 4, 5, 6, 9] {
        assert!(
            incoming
                .insert_node(TreeNode::boxed(key, key.saturating_add(100)))
                .is_none()
        );
    }

    held.absorb_absent(incoming);

    assert_eq!(in_order(&held), [1, 2, 4, 5, 6, 9]);
    assert_eq!(held.get(&4), Some(&4));
    assert_eq!(held.get(&5), Some(&105));
    assert_eq!(held.len(), 6);
    assert!(checked_height(&held.root, None, None).is_some());
}

#[test]
fn the_first_reached_key_is_the_lower_bound_of_a_monotone_predicate() {
    let tree = tree_of((0..200).step_by(2));

    assert_eq!(tree.first_reached(|key| *key >= 51), Some(&52));
    assert_eq!(tree.first_reached(|key| *key >= 1), Some(&2));
    assert_eq!(tree.first_reached(|key| *key > 198), None);
}

#[test]
fn removing_and_retaining_rebuild_a_balanced_tree_of_the_survivors() {
    let mut tree = tree_of(0..1_000);

    assert_eq!(tree.remove(&500), Some(500));
    tree.retain(|key, _value| key % 3 != 0);

    let expected: Vec<u32> = (0..1_000)
        .filter(|key| key % 3 != 0 && *key != 500)
        .collect();
    assert_eq!(in_order(&tree), expected);
    assert_eq!(tree.len(), expected.len());
    assert!(checked_height(&tree.root, None, None).is_some());
}
