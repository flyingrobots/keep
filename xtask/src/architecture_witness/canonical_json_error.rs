//! This module owns the typed refusals of the canonical JSON profile.

use std::error::Error;
use std::fmt;

/// A refusal of bytes outside `keep.architecture.witness.json/v1`.
///
/// Every offset is a byte offset into the refused input.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CanonicalJsonError {
    /// The input is not UTF-8.
    InvalidUtf8 {
        /// The length of the longest valid prefix.
        valid_up_to: usize,
    },
    /// The input ended inside a value.
    UnexpectedEnd,
    /// Bytes follow the one value the input may hold.
    TrailingBytes {
        /// Where the first trailing byte is.
        offset: usize,
    },
    /// A space, tab, line feed or carriage return stands between tokens.
    Whitespace {
        /// Where the whitespace is.
        offset: usize,
    },
    /// A byte that starts no admitted token, or the wrong punctuation.
    UnexpectedByte {
        /// Where the byte is.
        offset: usize,
        /// The byte found.
        found: u8,
    },
    /// `true`, `false` or `null`: the profile has no such values.
    UnsupportedLiteral {
        /// Where the literal starts.
        offset: usize,
    },
    /// A number with a sign, a fraction or an exponent.
    NumberNotUnsignedInteger {
        /// Where the refused character is.
        offset: usize,
    },
    /// A number other than `0` that starts with `0`.
    NumberLeadingZero {
        /// Where the number starts.
        offset: usize,
    },
    /// An integer above the profile's maximum.
    NumberExceedsMaximum {
        /// Where the number starts.
        offset: usize,
        /// The largest admitted integer.
        maximum: u64,
    },
    /// An escape the profile does not write: `\/`, a `\u` escape of a
    /// character that has a shorter form or needs none, uppercase
    /// hexadecimal, or a surrogate.
    EscapeNotCanonical {
        /// Where the backslash is.
        offset: usize,
    },
    /// A control character below U+0020 written without its escape.
    ControlCharacterUnescaped {
        /// Where the character is.
        offset: usize,
    },
    /// Containers nest deeper than the profile admits.
    DepthExceeded {
        /// Where the container that goes too deep opens.
        offset: usize,
        /// The deepest admitted nesting.
        maximum: usize,
    },
    /// An object names one member twice.
    MemberDuplicated {
        /// Where the second name starts.
        offset: usize,
        /// The repeated name.
        name: String,
    },
    /// An object's members are not in ascending UTF-16 code unit order.
    MemberOutOfOrder {
        /// Where the misplaced name starts.
        offset: usize,
        /// The misplaced name.
        name: String,
    },
}

impl fmt::Display for CanonicalJsonError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "bytes are outside the canonical JSON profile: {self:?}"
        )
    }
}

impl Error for CanonicalJsonError {}
