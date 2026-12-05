//! Each store adapter publishes the frozen layout cases under the identities
//! `conformance/layout/v1/layouts.tsv` freezes for them.
//!
//! The corpus is the oracle: it was built independently of the production
//! codec (`conformance/layout/v1/ORIGIN.md`), and no adapter is compared with
//! another. The staging laws are small; the durable laws are medium, because
//! each builds one store in an owned scratch directory.
//!
//! Delete when a published adapter conformance suite (#272) subsumes these laws.

pub mod support;

#[path = "adapter_layout_identity/suite.rs"]
mod suite;
