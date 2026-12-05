//! This module owns the laws for expanding `use` trees into bindings.

use super::super::rust_token::tokens;
use super::super::written_path::PathAnchor;
use super::{ImportBinding, UseTreeError, imports};

/// Each leaf as `(path, binding)`, with `*` for a glob and `_` for no name.
fn leaves(tree: &str) -> Result<Vec<(String, String)>, UseTreeError> {
    let leaves = imports(&tokens(tree).unwrap_or_default())?;
    Ok(leaves
        .into_iter()
        .map(|import| {
            let binding = match import.binding {
                ImportBinding::Named(name) => name,
                ImportBinding::Glob => "*".to_owned(),
                ImportBinding::Unnamed => "_".to_owned(),
            };
            (import.path.segments.join("::"), binding)
        })
        .collect())
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(path, binding)| ((*path).to_owned(), (*binding).to_owned()))
        .collect()
}

#[test]
fn a_simple_path_binds_its_last_segment() {
    assert_eq!(leaves("crate::a::B"), Ok(pairs(&[("crate::a::B", "B")])));
}

#[test]
fn a_rename_binds_the_new_name_and_keeps_the_path() {
    assert_eq!(
        leaves("crate::a::B as C"),
        Ok(pairs(&[("crate::a::B", "C")]))
    );
}

#[test]
fn nested_groups_expand_to_one_leaf_each() {
    assert_eq!(
        leaves("crate::{a, b::{c as d, e::*, self}, f as _,}"),
        Ok(pairs(&[
            ("crate::a", "a"),
            ("crate::b::c", "d"),
            ("crate::b::e", "*"),
            ("crate::b", "b"),
            ("crate::f", "_"),
        ]))
    );
}

#[test]
fn a_leading_separator_anchors_the_path_in_the_extern_prelude() {
    let anchors: Vec<PathAnchor> = imports(&tokens("::keep::A").unwrap_or_default())
        .unwrap_or_default()
        .into_iter()
        .map(|import| import.path.anchor)
        .collect();
    assert_eq!(anchors, [PathAnchor::ExternPrelude]);
}

#[test]
fn tokens_after_a_complete_tree_are_refused() {
    assert_eq!(leaves("crate::a b"), Err(UseTreeError::Malformed));
}

#[test]
fn an_unclosed_group_is_refused() {
    assert_eq!(leaves("crate::{a, b"), Err(UseTreeError::Malformed));
}

#[test]
fn groups_nested_past_the_depth_limit_are_refused() {
    let tree = format!("{}a{}", "{".repeat(17), "}".repeat(17));
    assert_eq!(leaves(&tree), Err(UseTreeError::TooDeep));
}

#[test]
fn each_leaf_of_a_top_level_group_keeps_its_own_anchor() {
    let anchors: Vec<(String, PathAnchor)> =
        imports(&tokens("{::std::fmt, crate::a::B, ::keep::{C, D}}").unwrap_or_default())
            .unwrap_or_default()
            .into_iter()
            .map(|import| (import.path.segments.join("::"), import.path.anchor))
            .collect();
    assert_eq!(
        anchors,
        [
            ("std::fmt".to_owned(), PathAnchor::ExternPrelude),
            ("crate::a::B".to_owned(), PathAnchor::Scope),
            ("keep::C".to_owned(), PathAnchor::ExternPrelude),
            ("keep::D".to_owned(), PathAnchor::ExternPrelude),
        ]
    );
}

#[test]
fn a_leading_separator_after_a_path_prefix_is_refused() {
    assert_eq!(leaves("crate::{::a}"), Err(UseTreeError::Malformed));
}
