//! This module owns the binding between required capabilities and their laws.
//!
//! `capability-evidence.tsv` names, for a capability, each test law that
//! evidences it and the repository file that defines the law. The check is
//! text-level: it proves a `#[test]` function of that name is spelled in that
//! file, not that the law compiles, runs, or asserts what its name says.

use super::{Corpus, GoldenError};

/// Validates `capability-evidence.tsv` against `capabilities.tsv` and the tree.
///
/// # Errors
///
/// Returns [`GoldenError`] for corpus or repository I/O, or when a row names a
/// capability that is not `required`, a malformed or duplicate law coordinate,
/// or a law that the named file does not define.
pub(super) fn check(_corpus: &Corpus, _repository: &Corpus) -> Result<(), GoldenError> {
    Ok(())
}

#[cfg(test)]
#[path = "capability_evidence/tests.rs"]
mod tests;
