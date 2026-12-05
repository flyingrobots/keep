//! This module owns the laws that hold the exception list to its observations.

use std::collections::BTreeSet;

use super::super::admit;
use super::super::import_direction_error::{AdapterImport, ImportDirectionError};
use super::super::import_exception::{IMPORT_EXCEPTIONS, INWARD_MOVE, ImportException};

const LISTED: ImportException = ImportException {
    file: "src/reference.rs",
    name: "Policy",
    owner: INWARD_MOVE,
};

fn import(file: &str, name: &str) -> AdapterImport {
    AdapterImport {
        file: file.to_owned(),
        name: name.to_owned(),
    }
}

#[test]
fn observed_imports_that_match_the_exception_list_are_admitted() {
    let observed = BTreeSet::from([import("src/reference.rs", "Policy")]);
    assert_eq!(admit(&observed, &[LISTED]), Ok(()));
}

#[test]
fn an_import_no_exception_lists_is_refused_by_name() {
    let observed = BTreeSet::from([
        import("src/reference.rs", "Policy"),
        import("src/store.rs", "Policy"),
    ]);
    assert_eq!(
        admit(&observed, &[LISTED]),
        Err(ImportDirectionError::ExceptionsDisagree {
            unlisted: vec![import("src/store.rs", "Policy")],
            stale: Vec::new(),
        })
    );
}

#[test]
fn an_exception_whose_import_no_longer_occurs_is_refused_as_stale() {
    assert_eq!(
        admit(&BTreeSet::new(), &[LISTED]),
        Err(ImportDirectionError::ExceptionsDisagree {
            unlisted: Vec::new(),
            stale: vec![LISTED],
        })
    );
}

#[test]
fn an_exception_for_one_name_does_not_cover_another_name_in_the_same_file() {
    let observed = BTreeSet::from([import("src/reference.rs", "ReadError")]);
    assert_eq!(
        admit(&observed, &[LISTED]),
        Err(ImportDirectionError::ExceptionsDisagree {
            unlisted: vec![import("src/reference.rs", "ReadError")],
            stale: vec![LISTED],
        })
    );
}

#[test]
fn the_disagreement_diagnostic_names_each_import_and_each_stale_owner() {
    let error = ImportDirectionError::ExceptionsDisagree {
        unlisted: vec![import("src/store.rs", "Policy")],
        stale: vec![LISTED],
    };
    assert_eq!(
        error.to_string(),
        "core and port modules must not name adapter-owned items; \
         `src/store.rs` names adapter-owned `Policy`; \
         stale exception: `src/reference.rs` no longer names `Policy` \
         (owner flyingrobots/keep#236)"
    );
}

/// The file-and-name pairs still permitted as exceptions.
///
/// Oracle: written by hand. It began as the 13 pairs the law observed on
/// `main` when it landed, and flyingrobots/keep#236 retired three of them.
/// It is deliberately not derived from `IMPORT_EXCEPTIONS`. Retiring an
/// exception removes its pair here in the same change, so a retired pair
/// cannot return without this set growing in review.
const PERMITTED_EXCEPTIONS: [(&str, &str); 10] = [
    ("src/reference/mod.rs", "RangeReadError"),
    ("src/reference/mod.rs", "ReconstructionError"),
    ("src/reference/port.rs", "RangeReadError"),
    ("src/reference/port.rs", "ReconstructionError"),
    ("src/reference/range_read.rs", "RangeReadError"),
    ("src/reference/range_read_tests.rs", "RangeReadError"),
    ("src/reference/reconstruction.rs", "ReconstructionError"),
    (
        "src/reference/reconstruction_tests.rs",
        "ReconstructionError",
    ),
    ("src/store/reference_port_tests.rs", "RangeReadError"),
    ("src/store/reference_port_tests.rs", "ReconstructionError"),
];

#[test]
fn the_exception_list_equals_the_permitted_pairs() {
    let listed: Vec<(&str, &str)> = IMPORT_EXCEPTIONS
        .iter()
        .map(|exception| (exception.file, exception.name))
        .collect();
    assert_eq!(listed, PERMITTED_EXCEPTIONS.to_vec());
}

#[test]
fn every_exception_is_owned_by_the_inward_move_and_listed_once_in_order() {
    let keys: Vec<(&str, &str)> = IMPORT_EXCEPTIONS
        .iter()
        .map(|exception| (exception.file, exception.name))
        .collect();
    let owners: BTreeSet<&str> = IMPORT_EXCEPTIONS
        .iter()
        .map(|exception| exception.owner)
        .collect();
    assert!(keys.is_sorted_by(|left, right| left < right), "{keys:?}");
    assert_eq!(owners, BTreeSet::from(["flyingrobots/keep#236"]));
}
