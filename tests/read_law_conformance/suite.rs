//! This module owns the composition of the read-law conformance laws: the
//! adapters under test, the laws that certify the honest ones, and the laws
//! that show each requirement can fail.

#[path = "absence_violation_laws.rs"]
mod absence_violation_laws;
#[path = "fixture_defect_laws.rs"]
mod fixture_defect_laws;
#[path = "law_outcome.rs"]
mod law_outcome;
#[path = "page_example_laws.rs"]
mod page_example_laws;
#[path = "range_violation_laws.rs"]
mod range_violation_laws;
#[path = "reconstruction_violation_laws.rs"]
mod reconstruction_violation_laws;
#[path = "reference_laws.rs"]
mod reference_laws;
#[path = "toy_adapter.rs"]
mod toy_adapter;
#[path = "toy_adapter_laws.rs"]
mod toy_adapter_laws;
#[path = "violation_report_laws.rs"]
mod violation_report_laws;

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "durable_laws.rs"]
mod durable_laws;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "../segment_filesystem_stage/sandbox.rs"]
#[allow(
    dead_code,
    reason = "these laws let the sandbox remove itself on drop and never observe the removal error"
)]
mod durable_sandbox;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "../support/populated_store.rs"]
#[allow(
    dead_code,
    reason = "each consumer uses a subset of the shared builder; none reads every receipt"
)]
mod populated_store;
