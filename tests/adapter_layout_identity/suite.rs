//! This module owns the composition of the adapter layout identity laws:
//! the port-level staging laws on every platform, and the durable read laws
//! on the admitted filesystem platforms.

#[path = "case_coverage_law.rs"]
mod case_coverage_law;
#[path = "frozen_layout_case.rs"]
mod frozen_layout_case;
#[path = "staging_laws.rs"]
mod staging_laws;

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
