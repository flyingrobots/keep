//! The published read laws, `keep::read_laws`, run from outside the crate
//! against the reference store, against a durable snapshot, and against an
//! adapter this file defines with its own receipt and error types.
//!
//! The honest adapters must pass. The same out-of-crate adapter, made wrong
//! in one way per law requirement, must break exactly that requirement:
//! those laws are the only evidence that the suite can fail.
//!
//! Only `keep::` public items are used. The reference and wrong-adapter
//! laws are small; the durable laws are medium, because each builds one
//! store in an owned scratch directory.

#![cfg(feature = "adapter-conformance")]

#[path = "read_law_conformance/suite.rs"]
mod suite;
