//! This module owns the 32-byte digest that names a checked policy.

use super::witness_error::{WitnessError, WitnessField};
use super::witness_text;

/// The digest's length in lowercase hexadecimal digits.
pub(super) const DIGEST_HEX_LENGTH: usize = 64;

/// The BLAKE3 digest of a policy's canonical preimage.
///
/// The value is held as the 64 lowercase hexadecimal digits the witness
/// carries. A digest read from a witness is a claim: it is the digest of a
/// policy only for a caller that computes the same value from that policy.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct PolicyDigest(String);

impl PolicyDigest {
    /// Admits 64 lowercase hexadecimal digits.
    ///
    /// # Errors
    ///
    /// Returns [`WitnessError::Text`] for any other length or alphabet.
    pub fn from_hex(hex: &str) -> Result<Self, WitnessError> {
        witness_text::lower_hex(WitnessField::PolicyDigest, hex, &[DIGEST_HEX_LENGTH]).map(Self)
    }

    /// Renders 32 digest bytes as lowercase hexadecimal.
    #[must_use]
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        let mut hex = String::with_capacity(DIGEST_HEX_LENGTH);
        for byte in bytes {
            let pair = format!("{byte:02x}");
            hex.push_str(&pair);
        }
        Self(hex)
    }

    /// The digest as 64 lowercase hexadecimal digits.
    #[must_use]
    pub fn as_hex(&self) -> &str {
        &self.0
    }
}
