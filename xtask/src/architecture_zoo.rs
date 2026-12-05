//! This module owns reading the adversarial architecture zoo corpus.
//!
//! The corpus under `conformance/architecture-zoo/v1` is a set of small
//! Rust source trees, each trying to break the import-direction law in one
//! way, with a manifest that states what each tree does and what each
//! enforcement mechanism did with it. The corpus is data: this module reads
//! it for tests and knows nothing about any mechanism. A mechanism's own
//! tests turn what it did into an [`observation::Observation`] and hold it
//! to the manifest.

pub(crate) mod fixture_tree;
pub(crate) mod manifest;
pub(crate) mod manifest_word;
pub(crate) mod observation;

mod manifest_tests;
mod observation_tests;
mod tests;

/// The fixtures for the blind spots `source_structure/rationale.md`
/// documents for the resolver, in its order, then the inherent-method one
/// the record for #255 adds. Named by hand: this list is an oracle.
pub(crate) const BLIND_SPOT_FIXTURES: [&str; 7] = [
    "macro-type-from-ungoverned-module",
    "include-in-ungoverned-module",
    "reexport-named-like-child-module",
    "include-reexported-by-ungoverned-module",
    "alias-generic",
    "cfg-attr-path-with-decoy",
    "inherent-method-implemented-by-adapter",
];
