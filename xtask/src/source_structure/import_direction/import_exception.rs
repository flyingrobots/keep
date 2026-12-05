//! This module owns the named exceptions to the import-direction law.
//!
//! Every entry is an adapter-owned name a governed module still names today.
//! The list may only shrink: the law refuses an import that is not listed
//! and refuses an entry that no longer occurs, and
//! `the_exception_list_equals_the_permitted_pairs` requires the list to equal
//! a hand-written set of the pairs still permitted. Retiring an exception
//! removes it from this list and from that set in the same change.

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

/// Moves the four adapter-owned types the reference core names inward.
pub(super) const INWARD_MOVE: &str = "flyingrobots/keep#236";

const fn inward_move(file: &'static str, name: &'static str) -> ImportException {
    ImportException {
        file,
        name,
        owner: INWARD_MOVE,
    }
}

/// The adapter-owned names governed modules name on `main`, sorted.
pub(super) const IMPORT_EXCEPTIONS: [ImportException; 10] = [
    inward_move("src/reference/mod.rs", "RangeReadError"),
    inward_move("src/reference/mod.rs", "ReconstructionError"),
    inward_move("src/reference/port.rs", "RangeReadError"),
    inward_move("src/reference/port.rs", "ReconstructionError"),
    inward_move("src/reference/range_read.rs", "RangeReadError"),
    inward_move("src/reference/range_read_tests.rs", "RangeReadError"),
    inward_move("src/reference/reconstruction.rs", "ReconstructionError"),
    inward_move(
        "src/reference/reconstruction_tests.rs",
        "ReconstructionError",
    ),
    inward_move("src/store/reference_port_tests.rs", "RangeReadError"),
    inward_move("src/store/reference_port_tests.rs", "ReconstructionError"),
];
