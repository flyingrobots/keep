//! This module owns the refusal-payload suite's fixture imports.

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "../golden_file_worldline/durable_fixture.rs"]
#[allow(dead_code, reason = "these laws use a subset of the durable fixture")]
mod durable_fixture;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "../segment_filesystem_stage/sandbox.rs"]
#[allow(dead_code, reason = "these laws use Drop cleanup")]
mod durable_sandbox;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "../support/populated_store.rs"]
#[allow(
    dead_code,
    reason = "each consumer uses a subset of the shared builder; none reads every receipt"
)]
mod populated_store;

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "chunk_verification_laws.rs"]
mod chunk_verification_laws;
#[cfg(target_os = "macos")]
#[path = "entry_spelling_laws.rs"]
mod entry_spelling_laws;
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "exact_record_laws.rs"]
mod exact_record_laws;
#[cfg(target_os = "macos")]
#[path = "mount_refusal_laws.rs"]
mod mount_refusal_laws;
#[path = "transfer_stop_laws.rs"]
mod transfer_stop_laws;
