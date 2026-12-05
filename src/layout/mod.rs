//! Canonical flat-layout identity and validated layout semantics.
//!
//! This module owns logical layout coordinates and laws. Boundary codecs live
//! in `adapters`; physical storage, ingestion, retention, and application
//! policy remain outside this module. The decode policy and the canonical
//! encoding failure live here because the core names them: a caller bounds a
//! decode with layout-owned values, and calculating a [`LayoutId`] can fail
//! only by failing to encode. The codecs that consume and produce them stay in
//! `adapters`.

mod admitted;
mod decode_policy;
mod decoded_admission;
mod encode_error;
mod entry;
mod entry_limit;
mod id;
mod id_mismatch;
mod range_plan;
mod range_plan_error;
mod record_length;
mod validation;
mod validation_error;

pub use admitted::AdmittedLayout;
#[allow(
    clippy::redundant_pub_crate,
    reason = "the reference adapter consumes this domain admission law"
)]
pub(crate) use admitted::check_entry_limit;
pub use decode_policy::LayoutDecodePolicy;
pub use encode_error::LayoutEncodeError;
pub use entry::LayoutEntry;
pub use entry_limit::{LayoutEntryLimit, LayoutEntryLimitError};
pub use id::LayoutId;
pub use id_mismatch::LayoutIdMismatch;
pub use range_plan::RangePlan;
pub use range_plan_error::RangePlanError;
pub use record_length::LayoutRecordLength;
pub use validation_error::LayoutValidationError;
