//! This module owns the value model and writer of the canonical JSON profile.
//!
//! `keep.architecture.witness.json/v1` has four kinds of value: object,
//! array, string and unsigned integer. One value has one encoding: no
//! whitespace, members in ascending UTF-16 code unit order of their names,
//! integers in shortest decimal form, and strings escaped by one rule.

/// One value of the profile.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum JsonValue {
    /// Members by name. The writer orders them; the parser admits them only
    /// in order and without repeats.
    Object(Vec<(String, Self)>),
    /// Items in the order given, which the profile keeps.
    Array(Vec<Self>),
    /// A sequence of Unicode scalar values, never normalized.
    String(String),
    /// An integer from zero to the profile's maximum.
    Unsigned(u64),
}

impl JsonValue {
    /// Builds an object from members with fixed names.
    pub(super) fn object<const COUNT: usize>(members: [(&str, Self); COUNT]) -> Self {
        Self::Object(
            members
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect(),
        )
    }

    /// Builds a string value.
    pub(super) fn string(text: &str) -> Self {
        Self::String(text.to_owned())
    }

    /// Writes the one canonical encoding of this value.
    ///
    /// Not yet implemented: nothing is written.
    pub(super) const fn to_canonical_bytes(&self) -> Vec<u8> {
        Vec::new()
    }
}
