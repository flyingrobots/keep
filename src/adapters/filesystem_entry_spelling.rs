//! This module owns exact protocol-entry spelling at the native lookup boundary.
//!
//! A refused lookup carries [`EntrySpellingMismatch`] as the payload of its
//! `InvalidData` `io::Error`, so callers recover it with `io::Error::get_ref`
//! and `downcast_ref` instead of parsing a message.

use std::ffi::{OsStr, OsString};
use std::{error::Error, fmt, io};

use cap_std::fs::Dir;

/// Verifies an existing entry before a lookup may read, reuse, or mutate it.
/// Absence is permitted so create-new operations can retain their atomicity.
///
/// Case-insensitive APFS resolves `head` when asked for `HEAD`, and folds more
/// than ASCII case. The directory listing is the only observation of the stored
/// spelling: `F_GETPATH` reports a name cached on the vnode, which for Keep's
/// hard-link publication can belong to another link of the same file. So a name
/// the lookup resolves must also appear byte-for-byte in the listing. This
/// costs one streaming scan of the parent per existing entry, allocates one name
/// at a time, and has no durability effect.
#[cfg(target_os = "macos")]
pub(super) fn require_exact(directory: &Dir, name: &OsStr) -> io::Result<()> {
    match directory.symlink_metadata(name) {
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(source) => return Err(source),
        Ok(_) => {}
    }
    for entry in directory.entries()? {
        if entry?.file_name() == name {
            return Ok(());
        }
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        EntrySpellingMismatch {
            expected: name.to_owned(),
        },
    ))
}

// Production Linux admission excludes casefold directories. Other platforms
// have no production admission; their repository fixtures retain old behavior.
#[cfg(not(target_os = "macos"))]
#[allow(
    clippy::missing_const_for_fn,
    clippy::unnecessary_wraps,
    reason = "this mirrors the fallible Darwin signature its callers share"
)]
pub(super) fn require_exact(_directory: &Dir, _name: &OsStr) -> io::Result<()> {
    Ok(())
}

/// A lookup resolved a name that no directory entry spells exactly.
///
/// A case-folding directory answers for `HEAD` when it holds `head`. Keep
/// never reads, reuses, or mutates such an entry: the lookup refuses with
/// this payload instead. Only the macOS adapter produces it, because the
/// Linux profile admits no case-folding directory; the type exists on every
/// platform so portable callers can name it.
///
/// The evidence is the one entry name the lookup asked for, exactly one path
/// component. It is a protocol name within its directory, never a path, and
/// never the differently spelled name the directory holds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EntrySpellingMismatch {
    pub(super) expected: OsString,
}

impl EntrySpellingMismatch {
    /// The exact entry name the lookup asked for and no entry spells.
    #[must_use]
    pub fn expected(&self) -> &OsStr {
        &self.expected
    }
}

impl fmt::Display for EntrySpellingMismatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "lookup resolved {} but no entry has that exact spelling",
            self.expected.display()
        )
    }
}

impl Error for EntrySpellingMismatch {}
