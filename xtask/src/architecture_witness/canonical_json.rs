//! This module owns the value model and writer of the canonical JSON profile.
//!
//! `keep.architecture.witness.json/v1` has four kinds of value: object,
//! array, string and unsigned integer. One value has one encoding: no
//! whitespace, members in ascending UTF-16 code unit order of their names,
//! integers in shortest decimal form, and strings escaped by one rule.

use std::cmp::Ordering;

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
    pub(super) fn to_canonical_bytes(&self) -> Vec<u8> {
        let mut text = String::new();
        self.write(&mut text);
        text.into_bytes()
    }

    fn write(&self, text: &mut String) {
        match self {
            Self::Object(members) => write_object(members, text),
            Self::Array(items) => {
                text.push('[');
                for (position, item) in items.iter().enumerate() {
                    if position != 0 {
                        text.push(',');
                    }
                    item.write(text);
                }
                text.push(']');
            }
            Self::String(value) => write_string(value, text),
            Self::Unsigned(value) => text.push_str(&value.to_string()),
        }
    }
}

/// Compares two member names as sequences of UTF-16 code units, the
/// property ordering of RFC 8785 section 3.2.3.
pub(super) fn member_order(left: &str, right: &str) -> Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

fn write_object(members: &[(String, JsonValue)], text: &mut String) {
    let mut ordered = members.iter().collect::<Vec<_>>();
    ordered.sort_by(|left, right| member_order(&left.0, &right.0));
    text.push('{');
    for (position, (name, value)) in ordered.into_iter().enumerate() {
        if position != 0 {
            text.push(',');
        }
        write_string(name, text);
        text.push(':');
        value.write(text);
    }
    text.push('}');
}

/// Writes a string under the profile's one escaping rule, which is that of
/// RFC 8785 section 3.2.2.2: `"` and `\` take a backslash; U+0008, U+0009,
/// U+000A, U+000C and U+000D take their two-character forms; every other
/// character below U+0020 takes `\u00` and two lowercase hexadecimal
/// digits; every other character is written as itself.
fn write_string(value: &str, text: &mut String) {
    text.push('"');
    for character in value.chars() {
        match character {
            '"' => text.push_str("\\\""),
            '\\' => text.push_str("\\\\"),
            '\u{8}' => text.push_str("\\b"),
            '\t' => text.push_str("\\t"),
            '\n' => text.push_str("\\n"),
            '\u{c}' => text.push_str("\\f"),
            '\r' => text.push_str("\\r"),
            control if control < '\u{20}' => {
                let escape = format!("\\u{:04x}", u32::from(control));
                text.push_str(&escape);
            }
            other => text.push(other),
        }
    }
    text.push('"');
}
