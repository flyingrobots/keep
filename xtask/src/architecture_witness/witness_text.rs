//! This module owns the alphabets and bounds of witness text fields.

use crate::protocol_admission::posix_relative_path;

use super::witness_error::{TextRefusal, WitnessError, WitnessField};

/// The longest repository-relative path a witness carries, in bytes.
pub(super) const PATH_MAXIMUM_BYTES: usize = 1_024;
/// The longest name, identifier or version a witness carries, in bytes.
pub(super) const NAME_MAXIMUM_BYTES: usize = 255;

/// Whether no witness text may hold `character`: U+0000 to U+001F and
/// U+007F to U+009F.
///
/// The set is written out. It is the format's and does not follow a
/// library's or a Unicode version's definition of a control character.
const fn is_refused_control(character: char) -> bool {
    matches!(character, '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}')
}

/// Admits non-empty text of at most `maximum` bytes with no refused control
/// character.
pub(super) fn bounded(
    field: WitnessField,
    value: &str,
    maximum: usize,
) -> Result<String, WitnessError> {
    let refusal = if value.is_empty() {
        TextRefusal::Empty
    } else if value.len() > maximum {
        TextRefusal::TooLong {
            maximum,
            observed: value.len(),
        }
    } else if value.chars().any(is_refused_control) {
        TextRefusal::ControlCharacter
    } else {
        return Ok(value.to_owned());
    };
    Err(WitnessError::Text { field, refusal })
}

/// Admits a bounded name.
pub(super) fn name(field: WitnessField, value: &str) -> Result<String, WitnessError> {
    bounded(field, value, NAME_MAXIMUM_BYTES)
}

/// Admits a bounded ASCII Rust identifier.
pub(super) fn identifier(field: WitnessField, value: &str) -> Result<String, WitnessError> {
    let admitted = name(field, value)?;
    let mut bytes = admitted.bytes();
    let starts = bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == b'_');
    if starts && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_') {
        Ok(admitted)
    } else {
        Err(WitnessError::Text {
            field,
            refusal: TextRefusal::NotIdentifier,
        })
    }
}

/// Admits a bounded repository-relative path under the path profile.
pub(super) fn source_path(field: WitnessField, value: &str) -> Result<String, WitnessError> {
    let admitted = bounded(field, value, PATH_MAXIMUM_BYTES)?;
    posix_relative_path(&admitted).map_err(|refusal| WitnessError::Path { field, refusal })?;
    Ok(admitted)
}

/// Admits lowercase hexadecimal of one of the admitted lengths.
pub(super) fn lower_hex(
    field: WitnessField,
    value: &str,
    lengths: &[usize],
) -> Result<String, WitnessError> {
    let refusal = if !lengths.contains(&value.len()) {
        TextRefusal::HexLength {
            observed: value.len(),
        }
    } else if !value
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        TextRefusal::NotLowerHex
    } else {
        return Ok(value.to_owned());
    };
    Err(WitnessError::Text { field, refusal })
}
