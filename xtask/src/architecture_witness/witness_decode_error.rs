//! This module owns the typed refusals of witness decoding.

use std::error::Error;
use std::fmt;

use super::canonical_json_error::CanonicalJsonError;
use super::witness_error::{WitnessError, WitnessField};

/// The object of the record a refusal names.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WitnessObject {
    /// The witness itself.
    Witness,
    /// The `checked_commit` member.
    CheckedCommit,
    /// One item of `exceptions_used`.
    Exception,
    /// One item of `known_limitations`.
    Limitation,
    /// One item of `violations`.
    Violation,
}

/// A kind of value in the canonical JSON profile.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JsonKind {
    /// An object.
    Object,
    /// An array.
    Array,
    /// A string.
    String,
    /// An unsigned integer.
    Unsigned,
}

/// A refusal to admit bytes as a witness.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WitnessDecodeError {
    /// The input is longer than any witness may be. Nothing was parsed.
    ExceedsMaximum {
        /// The largest admitted input in bytes.
        maximum: usize,
        /// The input's length in bytes.
        observed: usize,
    },
    /// The bytes are outside the canonical JSON profile.
    Json(CanonicalJsonError),
    /// An object carries a member this version does not define.
    UnknownMember {
        /// The object that carries it.
        object: WitnessObject,
        /// The member's name.
        name: String,
    },
    /// An object lacks a member this version requires.
    MissingMember {
        /// The object that lacks it.
        object: WitnessObject,
        /// The member's name.
        name: &'static str,
    },
    /// A value is of the wrong kind.
    WrongKind {
        /// The object concerned.
        object: WitnessObject,
        /// The member with the wrong kind, or `None` for the object itself.
        member: Option<&'static str>,
        /// The kind this version requires.
        expected: JsonKind,
    },
    /// `format` names another record.
    UnsupportedFormat {
        /// The name found.
        observed: String,
    },
    /// `format_version` names a version this decoder does not admit.
    UnsupportedVersion {
        /// The version found.
        observed: String,
    },
    /// A member with a closed vocabulary carries a word outside it.
    UnknownWord {
        /// The object that carries the member.
        object: WitnessObject,
        /// The member's name.
        member: &'static str,
        /// The word found.
        observed: String,
    },
    /// An array is not in strictly ascending order, so it is unsorted or
    /// repeats an item.
    NotAscending {
        /// The array.
        field: WitnessField,
        /// The index of the first item that does not follow its predecessor.
        index: usize,
    },
    /// `rule_version` is above the largest admitted rule version.
    RuleVersionExceedsMaximum {
        /// The largest admitted rule version.
        maximum: u32,
        /// The value found.
        observed: u64,
    },
    /// A field's value is refused by the record's validation.
    Invalid(WitnessError),
    /// The admitted value re-encodes to bytes other than the input.
    ///
    /// Every named noncanonical spelling has its own refusal above. This is
    /// the final comparison that holds if one was missed.
    NotCanonical,
}

impl fmt::Display for WitnessDecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(source) => write!(formatter, "witness is refused: {source}"),
            Self::Invalid(source) => write!(formatter, "witness is refused: {source}"),
            other => write!(formatter, "witness is refused: {other:?}"),
        }
    }
}

impl Error for WitnessDecodeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Json(source) => Some(source),
            Self::Invalid(source) => Some(source),
            _ => None,
        }
    }
}

impl From<CanonicalJsonError> for WitnessDecodeError {
    fn from(source: CanonicalJsonError) -> Self {
        Self::Json(source)
    }
}

impl From<WitnessError> for WitnessDecodeError {
    fn from(source: WitnessError) -> Self {
        Self::Invalid(source)
    }
}
