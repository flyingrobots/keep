//! This module owns the committed register of architectural exceptions.
//!
//! The register is empty and the target is that it stays empty. Adding an
//! entry changes three places: this list; the hand-written
//! `EXCEPTION_CEILING` in `exception_ratchet.rs`, which the list's length
//! must equal; and the decision record under `docs/adr/` that the entry
//! cites, one line of which must name the entry's file and name in
//! backticks. Changing an entry's scope, or swapping one entry for another,
//! leaves the count alone and still needs the decision record edited,
//! unless a line of that record already holds the new file and name.
//! `rationale.md` beside this file states the rule and that residual.

use super::architectural_exception::ArchitecturalException;

/// Every architectural exception on `main`, strictly sorted by file and name.
pub(super) const ARCHITECTURAL_EXCEPTIONS: &[ArchitecturalException] = &[];
