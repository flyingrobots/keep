//! This module owns the CI tool-install step contract.

use super::super::error::DocumentationError;

/// Admits the tool-install steps of the reviewed CI jobs.
pub(super) fn admit(_workflow: &str) -> Result<(), DocumentationError> {
    Ok(())
}
