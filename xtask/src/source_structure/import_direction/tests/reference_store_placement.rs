//! This module owns the laws for where the reference store sits.
//!
//! Oracle: each fixture states by hand which module owns `ReferenceStore`.
//! The two fixtures differ only in that owner, so the pair shows that the
//! refusal follows from placement under `adapters` and from nothing else.

use super::{names, observed};

/// A governed module that names the store three ways: through the crate
/// root, through the crate's own name, and by a qualified path.
const STORE: &str = "use crate::ReferenceStore;\nuse keep::ReferenceStore as Memory;\n\
    fn f(_: crate::ReferenceStore) {}\n";

/// The crate root once the store sits under `adapters` (flyingrobots/keep#289).
const ROOT_WITH_THE_STORE_UNDER_ADAPTERS: &str = "extern crate self as keep;\n\
    mod adapters;\nmod authenticated_read;\nmod pipeline;\nmod store;\n\
    pub use adapters::ReferenceStore;\n";

/// The crate root as it was while the store was a top-level module.
const ROOT_WITH_THE_STORE_AT_THE_TOP_LEVEL: &str = "extern crate self as keep;\n\
    mod adapters;\nmod authenticated_read;\nmod pipeline;\nmod reference;\nmod store;\n\
    pub use reference::ReferenceStore;\n";

#[test]
fn a_governed_module_naming_a_reference_store_item_under_adapters_is_refused() {
    assert_eq!(
        observed(&[
            ("src/lib.rs", ROOT_WITH_THE_STORE_UNDER_ADAPTERS),
            ("src/store.rs", STORE),
        ]),
        names(&[("src/store.rs", "ReferenceStore")])
    );
}

#[test]
fn a_governed_module_naming_the_nested_reference_module_by_path_is_refused() {
    let pipeline = "use crate::adapters::reference::store::ReferenceStore;\n";
    assert_eq!(
        observed(&[
            ("src/lib.rs", ROOT_WITH_THE_STORE_UNDER_ADAPTERS),
            ("src/pipeline.rs", pipeline),
        ]),
        names(&[("src/pipeline.rs", "ReferenceStore")])
    );
}

#[test]
fn the_same_names_were_not_refused_while_the_store_was_a_top_level_module() {
    let reference = "pub struct ReferenceStore;\n";
    assert_eq!(
        observed(&[
            ("src/lib.rs", ROOT_WITH_THE_STORE_AT_THE_TOP_LEVEL),
            ("src/reference.rs", reference),
            ("src/store.rs", STORE),
        ]),
        names(&[])
    );
}
