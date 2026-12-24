//! Admission of the real Linux filesystem below `KEEP_TEST_SCRATCH_ROOT`.
//!
//! Subject: every public route that admits the platform profile. The first two laws
//! are opposites, so each run selects the one that fits its filesystem:
//! `cargo xtask filesystem-campaign KIND --uses KEEP_TEST_SCRATCH_ROOT -- cargo
//! test --locked --all-features --test linux_filesystem_admission -- --ignored
//! --exact --nocapture LAW`. Oracle: the kind of the provisioned filesystem,
//! which its `mkfs` program and `/proc/self/mountinfo` establish.
//! Delete when a platform qualification suite opens stores on the same filesystems.

#![cfg(all(target_os = "linux", feature = "repository-tasks"))]

#[path = "linux_filesystem_admission/suite.rs"]
mod suite;
