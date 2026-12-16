//! This module owns the import-direction law tests over in-memory crates.
//!
//! Oracle: each fixture is written so that the adapter-owned names it uses
//! are known by construction (`Policy` and `ReadError` live in `adapters`);
//! the expected set is stated by hand, never computed by the resolver.

mod evasions;
mod exception_list;
mod module_placement;
mod policy_source_independence;
mod reference_store_placement;
mod refusals;
mod resolution_bounds;
mod witness_policy;
mod work_budget;

use std::collections::{BTreeMap, BTreeSet};

use super::import_direction_error::AdapterImport;
use super::observed_adapter_imports;

/// A crate root that declares every governed module and the ungoverned
/// `layout` and `reference`, re-exports two adapter-owned names and one core
/// name, and aliases itself as `keep`.
pub(super) const ROOT: &str = "extern crate self as keep;\n\
    mod adapters;\nmod authenticated_read;\nmod layout;\nmod pipeline;\nmod reference;\nmod store;\n\
    pub use adapters::{Policy, ReadError};\npub use layout::LayoutId;\n";

/// The fixture crate with `overrides` replacing or adding files.
pub(super) fn crate_with(overrides: &[(&str, &str)]) -> BTreeMap<String, String> {
    let defaults = [
        ("src/lib.rs", ROOT),
        ("src/authenticated_read.rs", ""),
        ("src/layout.rs", "pub struct LayoutId;\n"),
        ("src/pipeline.rs", ""),
        ("src/reference.rs", ""),
        ("src/store.rs", ""),
    ];
    defaults
        .iter()
        .chain(overrides)
        .map(|(file, text)| ((*file).to_owned(), (*text).to_owned()))
        .collect()
}

pub(super) fn observed(overrides: &[(&str, &str)]) -> BTreeSet<(String, String)> {
    observed_adapter_imports(&crate_with(overrides)).map_or_else(
        |error| BTreeSet::from([("refused".to_owned(), error.to_string())]),
        |imports| {
            imports
                .into_iter()
                .map(|AdapterImport { file, name }| (file, name))
                .collect()
        },
    )
}

pub(super) fn names(pairs: &[(&str, &str)]) -> BTreeSet<(String, String)> {
    pairs
        .iter()
        .map(|(file, name)| ((*file).to_owned(), (*name).to_owned()))
        .collect()
}

#[test]
fn a_governed_module_that_names_only_core_items_is_clean() {
    let pipeline = "use crate::LayoutId;\nuse crate::layout::LayoutId as Id;\nuse std::fmt;\n\
        fn f(_: LayoutId, _: Id) -> fmt::Result { Ok(()) }\n";
    assert_eq!(observed(&[("src/pipeline.rs", pipeline)]), names(&[]));
}

#[test]
fn a_direct_adapter_path_is_named_by_its_final_segment() {
    let pipeline = "use crate::adapters::policy::Policy;\n";
    assert_eq!(
        observed(&[("src/pipeline.rs", pipeline)]),
        names(&[("src/pipeline.rs", "Policy")])
    );
}

#[test]
fn an_adapter_item_imported_through_the_crate_root_reexport_is_named() {
    let store = "use crate::Policy;\n";
    assert_eq!(
        observed(&[("src/store.rs", store)]),
        names(&[("src/store.rs", "Policy")])
    );
}

#[test]
fn a_renamed_adapter_import_is_named_by_the_adapter_name() {
    let pipeline = "use crate::Policy as Rule;\nfn f(_: Rule) {}\n";
    assert_eq!(
        observed(&[("src/pipeline.rs", pipeline)]),
        names(&[("src/pipeline.rs", "Policy")])
    );
}

#[test]
fn every_adapter_leaf_of_a_nested_use_group_is_named() {
    let pipeline = "use crate::{LayoutId, adapters::{policy::{Policy}, read::ReadError as E}};\n";
    assert_eq!(
        observed(&[("src/pipeline.rs", pipeline)]),
        names(&[
            ("src/pipeline.rs", "Policy"),
            ("src/pipeline.rs", "ReadError")
        ])
    );
}

#[test]
fn an_adapter_name_used_through_a_root_glob_is_named() {
    let pipeline = "use crate::*;\nfn f(_: LayoutId) -> Policy { todo() }\n";
    assert_eq!(
        observed(&[("src/pipeline.rs", pipeline)]),
        names(&[("src/pipeline.rs", "Policy")])
    );
}

#[test]
fn a_root_glob_whose_adapter_names_go_unused_is_clean() {
    let pipeline = "use crate::*;\nfn f(_: LayoutId) {}\n";
    assert_eq!(observed(&[("src/pipeline.rs", pipeline)]), names(&[]));
}

#[test]
fn a_glob_over_an_adapter_module_is_named_as_unbounded() {
    let pipeline = "use crate::adapters::policy::*;\nfn f(_: std::fmt::Error) {}\n";
    assert_eq!(
        observed(&[("src/pipeline.rs", pipeline)]),
        names(&[("src/pipeline.rs", "*"), ("src/pipeline.rs", "policy")])
    );
}

#[test]
fn an_adapter_name_reached_through_super_is_named_in_the_child() {
    let pipeline = "mod child;\nuse crate::ReadError;\n";
    let child = "fn f() -> super::ReadError { todo() }\n";
    assert_eq!(
        observed(&[
            ("src/pipeline.rs", pipeline),
            ("src/pipeline/child.rs", child)
        ]),
        names(&[
            ("src/pipeline.rs", "ReadError"),
            ("src/pipeline/child.rs", "ReadError")
        ])
    );
}

#[test]
fn an_adapter_name_inherited_by_a_super_glob_is_named_in_the_child() {
    let pipeline = "mod child;\nuse crate::ReadError;\n";
    let child = "use super::*;\nfn f() -> ReadError { todo() }\n";
    assert_eq!(
        observed(&[
            ("src/pipeline.rs", pipeline),
            ("src/pipeline/child.rs", child)
        ]),
        names(&[
            ("src/pipeline.rs", "ReadError"),
            ("src/pipeline/child.rs", "ReadError")
        ])
    );
}

#[test]
fn an_aliased_adapter_module_does_not_hide_the_items_named_through_it() {
    let pipeline = "use crate::adapters as outer;\nfn f(_: outer::Policy) {}\n";
    assert_eq!(
        observed(&[("src/pipeline.rs", pipeline)]),
        names(&[
            ("src/pipeline.rs", "Policy"),
            ("src/pipeline.rs", "adapters")
        ])
    );
}

#[test]
fn a_qualified_adapter_path_outside_any_use_item_is_named() {
    let pipeline = "fn f() { let _ = crate::ReadError::Missing; }\n";
    assert_eq!(
        observed(&[("src/pipeline.rs", pipeline)]),
        names(&[("src/pipeline.rs", "ReadError")])
    );
}

#[test]
fn an_adapter_item_reexported_by_an_ungoverned_module_is_named() {
    let layout = "pub struct LayoutId;\npub use crate::adapters::policy::Policy as LayoutPolicy;\n";
    let pipeline = "use crate::layout::LayoutPolicy;\n";
    assert_eq!(
        observed(&[("src/layout.rs", layout), ("src/pipeline.rs", pipeline)]),
        names(&[("src/pipeline.rs", "LayoutPolicy")])
    );
}

#[test]
fn an_adapter_item_named_through_the_crate_self_alias_is_named() {
    let store = "use keep::Policy;\nfn f() -> ::keep::ReadError { todo() }\n";
    assert_eq!(
        observed(&[("src/store.rs", store)]),
        names(&[("src/store.rs", "Policy"), ("src/store.rs", "ReadError")])
    );
}

#[test]
fn comments_and_string_literals_that_spell_an_import_are_not_imports() {
    let pipeline = "// use crate::Policy;\n/* use crate::adapters::X; /* nested */ */\n\
        /// use crate::ReadError;\n\
        const TEXT: &str = \"use crate::Policy; \\\" crate::ReadError\";\n\
        const RAW: &str = r#\"use crate::adapters::X; \"quoted\" \"#;\n";
    assert_eq!(observed(&[("src/pipeline.rs", pipeline)]), names(&[]));
}

#[test]
fn a_test_module_is_governed_like_any_other() {
    let pipeline = "#[cfg(test)]\nmod tests {\n    use crate::ReadError;\n}\n";
    assert_eq!(
        observed(&[("src/pipeline.rs", pipeline)]),
        names(&[("src/pipeline.rs", "ReadError")])
    );
}

#[test]
fn a_path_attribute_places_the_module_it_annotates() {
    let pipeline = "#[cfg(test)]\n#[path = \"pipeline_laws.rs\"]\nmod tests;\n";
    let laws = "use super::super::Policy;\n";
    assert_eq!(
        observed(&[
            ("src/pipeline.rs", pipeline),
            ("src/pipeline_laws.rs", laws)
        ]),
        names(&[("src/pipeline_laws.rs", "Policy")])
    );
}

#[test]
fn an_ungoverned_module_may_name_adapter_items() {
    let layout =
        "pub struct LayoutId;\nuse crate::adapters::policy::Policy;\nuse crate::ReadError;\n";
    assert_eq!(observed(&[("src/layout.rs", layout)]), names(&[]));
}

#[test]
fn the_reference_store_may_name_adapter_items() {
    let reference = "use crate::adapters::policy::Policy;\nuse crate::ReadError;\n\
        fn f() -> super::adapters::read::ReadError { todo() }\n";
    assert_eq!(observed(&[("src/reference.rs", reference)]), names(&[]));
}
