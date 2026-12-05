//! This module owns the Keep Architecture Witness record.
//!
//! A witness states what one run of the import-direction check examined:
//! the checked commit, the policy it was held to, the mechanism that held
//! it, and what that mechanism found. The record is `keep.architecture.witness`
//! version `1.0.0`; its bytes follow the record-scoped canonical JSON profile
//! `keep.architecture.witness.json/v1`. The format page is
//! `docs/formats/architecture-witness/README.md`.
//!
//! This module defines the record only. Nothing here reads a repository,
//! runs a check or writes a file, and no command emits a witness yet.

mod canonical_json;
mod canonical_json_error;
mod canonical_json_parser;
mod checked_commit;
mod exception_entry;
mod known_limitation;
#[cfg(feature = "repository-tasks")]
mod policy;
mod policy_claim;
mod policy_digest;
#[cfg(feature = "repository-tasks")]
mod policy_error;
mod violation;
mod witness;
mod witness_decode_error;
mod witness_decoding;
mod witness_encoding;
mod witness_error;
mod witness_text;

// The laws build policies and read the schema, which need the repository
// tasks; the decoder alone is exercised by `tests/architecture_witness_fuzz.rs`.
#[cfg(all(test, feature = "repository-tasks"))]
mod tests;

pub use canonical_json_error::CanonicalJsonError;
pub use checked_commit::{CheckedCommit, TreeState};
pub use exception_entry::ExceptionEntry;
pub use known_limitation::{KnownLimitation, LimitationKind};
#[cfg(feature = "repository-tasks")]
pub use policy::{ArchitecturePolicy, PolicyParts, ResolverBounds};
pub use policy_claim::PolicyClaim;
pub use policy_digest::PolicyDigest;
#[cfg(feature = "repository-tasks")]
pub use policy_error::PolicyError;
pub use violation::Violation;
pub use witness::{ArchitectureWitness, WitnessFindings};
pub use witness_decode_error::{JsonKind, WitnessDecodeError, WitnessObject};
pub use witness_error::{TextRefusal, WitnessError, WitnessField};

/// The record's identifier, carried in its `format` member.
pub const WITNESS_FORMAT: &str = "keep.architecture.witness";
/// The record's version, carried in its `format_version` member.
pub const WITNESS_FORMAT_VERSION: &str = "1.0.0";
/// The canonical JSON profile the record's bytes follow.
pub const WITNESS_JSON_PROFILE: &str = "keep.architecture.witness.json/v1";
/// The largest canonical encoding a witness may have, in bytes.
///
/// A Parley-vous record above 65,536 bytes moves to a sidecar. This bound
/// leaves 4,096 bytes for that protocol's envelope, so an admitted witness
/// always fits one line.
pub const WITNESS_MAXIMUM_BYTES: usize = 61_440;
/// The largest unsigned integer the profile admits: 2^53 - 1.
pub const JSON_MAXIMUM_INTEGER: u64 = 9_007_199_254_740_991;
/// The deepest container nesting the profile admits for this record.
pub const JSON_MAXIMUM_DEPTH: usize = 3;
