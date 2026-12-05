//! This module owns single-field mutation of a golden fixture.

use super::super::{ArchitectureWitness, WitnessDecodeError};

/// A replacement of bytes that occur exactly once in a fixture.
pub(super) struct Swap {
    fixture: &'static [u8],
    find: &'static [u8],
    replace: &'static [u8],
}

/// Replaces the one occurrence of `find` in `fixture` with `replace`.
pub(super) const fn swap(
    fixture: &'static [u8],
    find: &'static [u8],
    replace: &'static [u8],
) -> Swap {
    Swap {
        fixture,
        find,
        replace,
    }
}

impl Swap {
    /// States what the swap breaks and the exact refusal it must draw.
    ///
    /// `refusal` receives the offset `find` had in the fixture plus `shift`.
    /// The offset comes from the fixture, never from the decoder.
    pub(super) const fn breaks(
        self,
        rule: &'static str,
        shift: usize,
        refusal: fn(usize) -> WitnessDecodeError,
    ) -> Mutation {
        Mutation {
            swap: self,
            rule,
            shift,
            refusal,
        }
    }
}

/// One change to one fixture and the exact refusal it must draw.
pub(super) struct Mutation {
    swap: Swap,
    rule: &'static str,
    shift: usize,
    refusal: fn(usize) -> WitnessDecodeError,
}

/// The offset of the one occurrence of `find` in `fixture`.
pub(super) fn only_offset(fixture: &[u8], find: &[u8]) -> Result<usize, String> {
    let places = fixture
        .windows(find.len())
        .enumerate()
        .filter(|(_, window)| *window == find)
        .map(|(offset, _)| offset)
        .collect::<Vec<_>>();
    match places.as_slice() {
        [offset] => Ok(*offset),
        _ => Err(format!(
            "{:?} occurs {} times in the fixture, not once",
            String::from_utf8_lossy(find),
            places.len()
        )),
    }
}

/// `fixture` with the bytes at `offset..offset + length` replaced.
pub(super) fn replaced(
    fixture: &[u8],
    offset: usize,
    length: usize,
    replace: &[u8],
) -> Result<Vec<u8>, String> {
    let (before, rest) = fixture
        .split_at_checked(offset)
        .ok_or("the offset is outside the fixture")?;
    let (_, after) = rest
        .split_at_checked(length)
        .ok_or("the replaced bytes run past the fixture")?;
    Ok([before, replace, after].concat())
}

/// Requires every mutation to be refused with exactly its stated refusal.
pub(super) fn assert_each_is_refused(
    mutations: &[Mutation],
    expected_count: usize,
) -> Result<(), String> {
    for mutation in mutations {
        let Swap {
            fixture,
            find,
            replace,
        } = mutation.swap;
        let offset = only_offset(fixture, find)?;
        let mutated = replaced(fixture, offset, find.len(), replace)?;
        assert_eq!(
            ArchitectureWitness::decode(&mutated),
            Err((mutation.refusal)(offset.saturating_add(mutation.shift))),
            "the mutation that breaks {}",
            mutation.rule
        );
    }
    assert_eq!(mutations.len(), expected_count, "mutations exercised");
    Ok(())
}
