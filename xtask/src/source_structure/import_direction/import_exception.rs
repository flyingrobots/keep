//! This module owns the named exceptions to the import-direction law.
//!
//! Every entry is an adapter-owned name a governed module still names today.
//! The list may only shrink: the law refuses an import that is not listed
//! and refuses an entry that no longer occurs, and
//! `every_exception_is_one_of_the_landing_pairs` holds each entry to a
//! hand-written set of the 13 pairs the law landed with. All 13 retired
//! when the reference store stopped being governed as core.

/// One adapter-owned name a governed file is still allowed to name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ImportException {
    /// Repository-relative path of the importing file.
    pub(crate) file: &'static str,
    /// The adapter-owned name as the file writes it.
    pub(crate) name: &'static str,
    /// The issue that removes the import.
    pub(crate) owner: &'static str,
}

/// The adapter-owned names governed modules name on `main`, sorted.
pub(super) const IMPORT_EXCEPTIONS: [ImportException; 0] = [];
