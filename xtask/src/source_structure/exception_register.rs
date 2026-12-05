//! This module owns the committed register of architectural exceptions.
//!
//! The register is empty and the target is that it stays empty. Adding an
//! entry changes two reviewed places: this list, and the hand-written
//! `EXCEPTION_CEILING` in `exception_ratchet.rs`, which the list's length
//! must equal. Each entry names the approved decision record that permits
//! it; `rationale.md` beside this file states the rule.

use super::architectural_exception::ArchitecturalException;

/// Every architectural exception on `main`, strictly sorted by file and name.
pub(super) const ARCHITECTURAL_EXCEPTIONS: &[ArchitecturalException] = &[];
