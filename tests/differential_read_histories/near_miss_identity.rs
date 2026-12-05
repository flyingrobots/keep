//! This module owns near-miss identities: a stored identity with exactly one
//! coordinate of its canonical text changed.
//!
//! A near miss is well formed and parses, so it reaches the adapter; it names
//! no content either adapter holds. An adapter that matched identities
//! loosely (by digest alone, by a digest prefix, or ignoring the length
//! coordinate) would serve one, and the strict adapter would refuse it.

use std::error::Error;
use std::fmt::Display;
use std::str::FromStr;

/// The digest is the last `:`-separated field: 64 lowercase hex digits.
pub(super) const DIGEST_DIGITS: usize = 64;

/// One more byte: the smallest longer claim a blob identity can make.
pub(super) const BLOB_LENGTH_STEP: u64 = 1;
/// One more layout entry: the text codec refuses a layout record length that
/// is not a whole number of entries, so this is the smallest longer claim a
/// layout identity can make and still reach an adapter.
pub(super) const LAYOUT_LENGTH_STEP: u64 = 44;

/// Which text coordinate differs from the stored identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum NearMiss {
    /// The digest hex digit at this zero-based position.
    DigestDigit(usize),
    /// The decimal length coordinate, this much larger; the digest is
    /// unchanged.
    LongerBy(u64),
}

/// The identity whose canonical text differs from `stored` as `change` says.
///
/// # Errors
///
/// Returns an error when the text has no such coordinate or the changed text
/// is not a canonical identity of the same type.
pub(super) fn near_miss<I>(stored: &I, change: NearMiss) -> Result<I, Box<dyn Error>>
where
    I: Display + FromStr + PartialEq,
    I::Err: Error + 'static,
{
    let text = stored.to_string();
    let (head, digest) = text.rsplit_once(':').ok_or("identity text has no digest")?;
    let changed = match change {
        NearMiss::DigestDigit(position) => format!("{head}:{}", other_digit(digest, position)?),
        NearMiss::LongerBy(excess) => {
            let (prefix, length) = head.rsplit_once(':').ok_or("identity text has no length")?;
            let longer = length
                .parse::<u64>()?
                .checked_add(excess)
                .ok_or("length overflow")?;
            format!("{prefix}:{longer}:{digest}")
        }
    };
    let near: I = changed.parse()?;
    if near == *stored {
        return Err("the near miss equals the stored identity".into());
    }
    Ok(near)
}

fn other_digit(digest: &str, position: usize) -> Result<String, Box<dyn Error>> {
    if position >= digest.len() || !digest.is_ascii() {
        return Err("digest has no such digit".into());
    }
    Ok(digest
        .char_indices()
        .map(|(index, digit)| match (index == position, digit) {
            (false, digit) => digit,
            (true, '0') => '1',
            (true, _) => '0',
        })
        .collect())
}
