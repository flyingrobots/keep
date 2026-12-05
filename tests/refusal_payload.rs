//! Public laws that every refusal payload crossing a public boundary can be named.
//!
//! Each law provokes one refusal through the public entry point that produces
//! it, downcasts the `io::Error` payload to its public type, and asserts the
//! exact evidence. The decision record is
//! `docs/adr/preserve-typed-storage-refusals.md`.

#[path = "refusal_payload/suite.rs"]
mod suite;
