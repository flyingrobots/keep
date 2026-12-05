//! Alphabet laws: the control characters no witness text may hold are the
//! code points U+0000 to U+001F and U+007F to U+009F, and no others.
//!
//! Oracle: the set the format page states under "Field bounds".

use super::super::{TextRefusal, Violation, WitnessError, WitnessField};
use super::Law;

/// A violation name holding one character between two letters.
fn name_holding(character: char) -> Result<Violation, WitnessError> {
    Violation::new("src/store.rs", &format!("a{character}b"))
}

const REFUSED: Result<Violation, WitnessError> = Err(WitnessError::Text {
    field: WitnessField::ViolationName,
    refusal: TextRefusal::ControlCharacter,
});

#[test]
fn the_last_c0_control_is_refused() {
    assert_eq!(name_holding('\u{1f}'), REFUSED);
}

#[test]
fn the_space_after_the_c0_controls_is_admitted() -> Law {
    assert_eq!(name_holding('\u{20}')?.name(), "a b");
    Ok(())
}

#[test]
fn the_tilde_before_delete_is_admitted() -> Law {
    assert_eq!(name_holding('\u{7e}')?.name(), "a~b");
    Ok(())
}

#[test]
fn delete_is_refused() {
    assert_eq!(name_holding('\u{7f}'), REFUSED);
}

#[test]
fn the_first_c1_control_is_refused() {
    assert_eq!(name_holding('\u{80}'), REFUSED);
}

#[test]
fn the_last_c1_control_is_refused() {
    assert_eq!(name_holding('\u{9f}'), REFUSED);
}

#[test]
fn the_no_break_space_after_the_c1_controls_is_admitted() -> Law {
    assert_eq!(name_holding('\u{a0}')?.name(), "a\u{a0}b");
    Ok(())
}

/// The same set governs a decoded witness: U+0085 written as itself in a
/// fixture is refused by the field, not by the JSON profile.
#[test]
fn a_decoded_name_holding_a_c1_control_is_refused() -> Law {
    use super::super::{ArchitectureWitness, WitnessDecodeError};
    use super::mutation::{only_offset, replaced};
    let find = b"\"name\":\"*\"";
    let offset = only_offset(super::VIOLATION, find)?;
    let mutated = replaced(
        super::VIOLATION,
        offset,
        find.len(),
        "\"name\":\"\u{85}\"".as_bytes(),
    )?;
    assert_eq!(
        ArchitectureWitness::decode(&mutated),
        Err(WitnessDecodeError::Invalid(WitnessError::Text {
            field: WitnessField::ViolationName,
            refusal: TextRefusal::ControlCharacter,
        }))
    );
    Ok(())
}
