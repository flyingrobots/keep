//! This module owns the laws for spellings that once passed the law unseen.
//!
//! Oracle: as in the parent module, `Policy` and `ReadError` are
//! adapter-owned by construction and each expected set is stated by hand.

use super::super::import_direction_error::ImportDirectionError;
use super::super::observed_adapter_imports;
use super::{ROOT, crate_with, names, observed};

#[test]
fn super_written_after_self_still_climbs_to_the_parent() {
    let store = "use self::super::ReadError;\nfn f(_: self::super::Policy) {}\n";
    assert_eq!(
        observed(&[("src/store.rs", store)]),
        names(&[("src/store.rs", "Policy"), ("src/store.rs", "ReadError")])
    );
}

#[test]
fn a_crate_self_alias_declared_in_a_governed_module_is_followed() {
    let store = "extern crate self as zz;\nuse zz::Policy;\n";
    assert_eq!(
        observed(&[("src/store.rs", store)]),
        names(&[("src/store.rs", "Policy")])
    );
}

#[test]
fn a_core_qualified_include_in_a_governed_module_is_refused() {
    let reference = "core::include!(\"generated.rs\");\n";
    assert_eq!(
        observed_adapter_imports(&crate_with(&[("src/reference.rs", reference)])),
        Err(ImportDirectionError::IncludedSource {
            file: "src/reference.rs".to_owned()
        })
    );
}

#[test]
fn a_std_qualified_include_in_a_governed_module_is_refused() {
    let reference = "::std::include!(\"generated.rs\");\n";
    assert_eq!(
        observed_adapter_imports(&crate_with(&[("src/reference.rs", reference)])),
        Err(ImportDirectionError::IncludedSource {
            file: "src/reference.rs".to_owned()
        })
    );
}

#[test]
fn a_type_alias_in_an_ungoverned_module_does_not_launder_an_adapter_item() {
    let layout = "pub struct LayoutId;\n\
        pub(crate) type Launder = crate::adapters::policy::Policy;\n";
    let reference = "use crate::layout::Launder;\n";
    assert_eq!(
        observed(&[("src/layout.rs", layout), ("src/reference.rs", reference)]),
        names(&[("src/reference.rs", "Launder")])
    );
}

#[test]
fn a_type_alias_at_the_crate_root_does_not_launder_an_adapter_item() {
    let root = format!("{ROOT}type Rooted = adapters::Policy;\n");
    let reference = "fn f(_: crate::Rooted) {}\n";
    assert_eq!(
        observed(&[("src/lib.rs", &root), ("src/reference.rs", reference)]),
        names(&[("src/reference.rs", "Rooted")])
    );
}

#[test]
fn an_associated_type_is_not_a_name_of_its_module() {
    let layout = "pub struct LayoutId;\n\
        impl Port for LayoutId { type Out = crate::adapters::policy::Policy; }\n";
    let reference = "use crate::layout::Out;\n";
    assert_eq!(
        observed(&[("src/layout.rs", layout), ("src/reference.rs", reference)]),
        names(&[])
    );
}

#[test]
fn a_raw_identifier_spelling_a_keyword_is_not_that_keyword() {
    let store = "fn f() { let r#use = 1; let r#mod = r#use; let r#type = r#mod; }\n";
    assert_eq!(observed(&[("src/store.rs", store)]), names(&[]));
}

#[test]
fn inline_modules_twinned_by_cfg_are_read_as_one_module() {
    let store = "#[cfg(unix)]\nmod twin { use crate::Policy; }\n\
        #[cfg(not(unix))]\nmod twin { use crate::ReadError; }\n";
    assert_eq!(
        observed(&[("src/store.rs", store)]),
        names(&[("src/store.rs", "Policy"), ("src/store.rs", "ReadError")])
    );
}

#[test]
fn a_raw_spelled_reexport_is_the_name_it_denotes() {
    let store = "use crate::r#Policy;\n";
    assert_eq!(
        observed(&[("src/store.rs", store)]),
        names(&[("src/store.rs", "Policy")])
    );
}

#[test]
fn a_raw_spelled_adapter_module_is_the_adapter_module() {
    let store = "use crate::r#adapters::policy::Policy;\n";
    assert_eq!(
        observed(&[("src/store.rs", store)]),
        names(&[("src/store.rs", "Policy")])
    );
}

#[test]
fn a_raw_spelled_name_in_type_position_is_the_name_it_denotes() {
    let store = "fn f(_: crate::r#ReadError) {}\n";
    assert_eq!(
        observed(&[("src/store.rs", store)]),
        names(&[("src/store.rs", "ReadError")])
    );
}

#[test]
fn a_raw_spelled_include_in_a_governed_module_is_refused() {
    let reference = "r#include!(\"generated.rs\");\n";
    assert_eq!(
        observed_adapter_imports(&crate_with(&[("src/reference.rs", reference)])),
        Err(ImportDirectionError::IncludedSource {
            file: "src/reference.rs".to_owned()
        })
    );
}

#[test]
fn a_renamed_include_import_in_a_governed_module_is_refused() {
    let reference = "use core::include as splice;\nsplice!(\"generated.rs\");\n";
    assert_eq!(
        observed_adapter_imports(&crate_with(&[("src/reference.rs", reference)])),
        Err(ImportDirectionError::IncludedSource {
            file: "src/reference.rs".to_owned()
        })
    );
}
