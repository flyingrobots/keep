//! This module owns the published read laws of the content-store port: the
//! conformance suite an adapter author runs against their own
//! [`ContentReads`](crate::ContentReads) implementation.
//!
//! The module is published as `keep::conformance::read_laws` and exists only
//! with the `adapter-conformance` feature. The feature adds these items and
//! changes nothing else: identity, encoding, verification and durability
//! behave the same with it on or off.
//!
//! # The laws
//!
//! - [`reconstructs_exactly`]: a present blob reconstructs to exactly its
//!   bytes through both entry points, with equal receipts.
//! - [`ranges_exactly`]: every requested range emits exactly that slice,
//!   and a range past the end refuses as such with nothing written.
//! - [`absence_refuses`]: an absent blob is reported absent and refused as
//!   absent with nothing written.
//!
//! Each law returns `Ok(())` or a [`ReadLawViolation`] that names the law
//! and carries the observation that broke it. No law panics, and no law
//! needs anything the public API does not offer: the caller supplies
//! identities, the expected bytes, and a [`RefusalOracle`] that recognises
//! the adapter's own refusals.
//!
//! # What passing shows
//!
//! Passing shows that the adapter satisfied these three laws, at
//! [`READ_LAW_SUITE_VERSION`], for the fixtures the caller chose. It shows
//! nothing about authentication of the bytes before they are emitted,
//! exact-layout range reads, interruption recovery, corruption detection,
//! retention or durability, and nothing about content the fixtures did not
//! include.
//!
//! # Example
//!
//! The reference store is held to the laws here like any other adapter; an
//! adapter author puts their own type in its place. The adapter-author page,
//! `docs/architecture/content-store/read-laws.md`, shows this same source; a
//! law in `tests/read_law_conformance` holds the two copies equal.
//!
//! ```
//! use std::io::Cursor;
//!
//! use keep::conformance::read_laws::{
//!     RefusalOracle, absence_refuses, ranges_exactly, reconstructs_exactly,
//! };
//! use keep::{
//!     BlobId, ByteLength, ByteOffset, ByteRange, ContentStaging, LayoutEntryLimit,
//!     RangePlanError, RangeReadError, ReconstructionError, ReferenceStore,
//!     ReferenceStoreCapacity, StagedContent, StagingLimits,
//! };
//!
//! // How this adapter names the two refusals the laws require.
//! const ORACLE: RefusalOracle<ReferenceStore> = RefusalOracle {
//!     past_end: |refusal| {
//!         matches!(
//!             refusal,
//!             RangeReadError::RangePlan(RangePlanError::OutOfBounds { .. })
//!         )
//!     },
//!     absent: |refusal| matches!(refusal, ReconstructionError::BlobMissing { .. }),
//! };
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     // The fixture: content the caller knows, stored in the adapter.
//!     let content = b"bytes the fixture chose";
//!     let mut store = ReferenceStore::new(ReferenceStoreCapacity::new(1024));
//!     let staged = ContentStaging::stage(
//!         &mut store,
//!         &mut Cursor::new(content),
//!         StagingLimits::entries(LayoutEntryLimit::MAXIMUM),
//!     )?;
//!     let receipt = StagedContent::commit(staged)?;
//!     let (target, layout_id) = (receipt.target(), receipt.layout_id());
//!
//!     reconstructs_exactly(&store, target, layout_id, content)?;
//!     let ranges = [
//!         ByteRange::new(ByteOffset::new(0), ByteLength::new(5))?,
//!         ByteRange::new(ByteOffset::new(23), ByteLength::new(0))?,
//!     ];
//!     ranges_exactly(&store, &ORACLE, target, content, &ranges)?;
//!     absence_refuses(&store, &ORACLE, BlobId::hash_bytes(b"never stored")?)?;
//!     Ok(())
//! }
//! ```

mod absence_law;
mod content_difference;
mod fixture_defect;
mod membership;
mod observation;
mod observation_message;
mod range_law;
mod read_law;
mod reconstruction_law;
mod refusal_oracle;
mod refusal_probe;
mod suite_version;
mod violation;

pub use absence_law::absence_refuses;
pub use content_difference::ContentDifference;
pub use fixture_defect::ReadLawFixtureDefect;
pub use membership::Membership;
pub use observation::{ReadLawObservation, ReconstructionEntry};
pub use range_law::ranges_exactly;
pub use read_law::ReadLaw;
pub use reconstruction_law::reconstructs_exactly;
pub use refusal_oracle::RefusalOracle;
pub use refusal_probe::RefusalProbe;
pub use suite_version::ReadLawSuiteVersion;
pub use violation::ReadLawViolation;

/// The version of the read-law suite this build publishes.
///
/// Record it beside any statement that an adapter passed the laws.
pub const READ_LAW_SUITE_VERSION: ReadLawSuiteVersion = ReadLawSuiteVersion::CURRENT;
