//! This module owns the refusal-payload suite's fixture imports.

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[path = "../segment_filesystem_stage/sandbox.rs"]
#[allow(dead_code, reason = "these laws use Drop cleanup")]
mod durable_sandbox;

#[cfg(target_os = "macos")]
#[path = "mount_refusal_laws.rs"]
mod mount_refusal_laws;
