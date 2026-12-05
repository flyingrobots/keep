//! This module owns strict parsing of the canonical JSON profile.

use super::canonical_json::JsonValue;
use super::canonical_json_error::CanonicalJsonError;

/// Parses one canonical value that must fill the whole input.
///
/// Not yet implemented: every input is refused.
pub(super) const fn parse(_input: &[u8]) -> Result<JsonValue, CanonicalJsonError> {
    Err(CanonicalJsonError::UnexpectedEnd)
}
