//! This module owns reading the adversarial architecture zoo corpus.
//!
//! The corpus under `conformance/architecture-zoo/v1` is a set of small
//! Rust source trees, each trying to break the import-direction law in one
//! way, with a manifest that states what each tree does and what each
//! enforcement mechanism did with it. The corpus is data: this module reads
//! it for tests and knows nothing about any mechanism. A mechanism's own
//! tests turn what it did into an [`observation::Observation`] and hold it
//! to the manifest.

pub(crate) mod carried_fixture;
pub(crate) mod fixture_tree;
pub(crate) mod manifest;
pub(crate) mod manifest_word;
pub(crate) mod module_reach;
pub(crate) mod observation;

mod manifest_tests;
mod observation_tests;
mod tests;

/// A fixture for each blind spot `source_structure/rationale.md` documents
/// for the resolver, in its order, then the inherent-method one the record
/// for #255 adds. Named by hand: this list is an oracle.
pub(crate) const BLIND_SPOT_FIXTURES: [&str; 13] = [
    "macro-type-from-ungoverned-module",
    "include-in-ungoverned-module",
    "reexport-named-like-child-module",
    "reexport-named-like-top-level-module",
    "include-reexported-by-ungoverned-module",
    "alias-generic",
    "alias-block-local-returned",
    "alias-wrapping",
    "value-const-of-adapter-type",
    "value-static-of-adapter-type",
    "value-function-returns-adapter-type",
    "cfg-attr-path-with-decoy",
    "inherent-method-implemented-by-adapter",
];

/// The modules the base tree governs. A mechanism that stops governing one
/// of them must lose a detection, so each needs a violation of its own.
pub(crate) const GOVERNED_BASE_MODULES: [&str; 3] = ["authenticated_read", "pipeline", "store"];

/// Whether `file` belongs to the top-level module `module` of a fixture.
pub(crate) fn is_file_of_module(file: &str, module: &str) -> bool {
    file == format!("src/{module}.rs") || file.starts_with(&format!("src/{module}/"))
}
