//! This module owns the laws that hold the exception list to its observations.

use std::collections::BTreeSet;

use super::super::admit;
use super::super::import_direction_error::{AdapterImport, ImportDirectionError};
use super::super::import_exception::{IMPORT_EXCEPTIONS, ImportException};
use super::super::observed_adapter_imports;
use super::crate_with;

/// The issue that owned every exception the law landed with.
const INWARD_MOVE: &str = "flyingrobots/keep#236";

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

/// The file-and-name pairs the law observed on `main` when it landed.
///
/// Oracle: written by hand from that observation and from the four types
/// flyingrobots/keep#236 moves inward. It is deliberately not derived from
/// `IMPORT_EXCEPTIONS`, so the list can lose entries but never gain or
/// swap one without this set changing in review.
///
/// Eleven of the 13 pairs sit in `src/reference`, which the law no longer
/// governs, so they can never be observed and would be refused as stale if
/// listed. The two `src/store/reference_port_tests.rs` pairs remain
/// listable: `src/store` is governed, so a new file of that name that names
/// `RangeReadError` or `ReconstructionError` could be listed again with no
/// change to this set. flyingrobots/keep#285 pins the count at zero.
const LANDING_SET: [(&str, &str); 13] = [
    ("src/reference/ingestion_error.rs", "LayoutEncodeError"),
    ("src/reference/mod.rs", "RangeReadError"),
    ("src/reference/mod.rs", "ReconstructionError"),
    ("src/reference/port.rs", "RangeReadError"),
    ("src/reference/port.rs", "ReconstructionError"),
    ("src/reference/range_read.rs", "LayoutDecodePolicy"),
    ("src/reference/range_read.rs", "RangeReadError"),
    ("src/reference/range_read_tests.rs", "RangeReadError"),
    ("src/reference/reconstruction.rs", "LayoutDecodePolicy"),
    ("src/reference/reconstruction.rs", "ReconstructionError"),
    (
        "src/reference/reconstruction_tests.rs",
        "ReconstructionError",
    ),
    ("src/store/reference_port_tests.rs", "RangeReadError"),
    ("src/store/reference_port_tests.rs", "ReconstructionError"),
];

#[test]
fn every_exception_is_one_of_the_landing_pairs() {
    let outside: Vec<(&str, &str)> = IMPORT_EXCEPTIONS
        .iter()
        .map(|exception| (exception.file, exception.name))
        .filter(|pair| !LANDING_SET.contains(pair))
        .collect();
    assert_eq!(outside, Vec::<(&str, &str)>::new());
}

/// Restated as a universal so it also holds of an empty list: no entry has
/// an owner other than the inward move, and the entries are strictly sorted.
#[test]
fn every_exception_is_owned_by_the_inward_move_and_listed_once_in_order() {
    let keys: Vec<(&str, &str)> = IMPORT_EXCEPTIONS
        .iter()
        .map(|exception| (exception.file, exception.name))
        .collect();
    let other_owners: BTreeSet<&str> = IMPORT_EXCEPTIONS
        .iter()
        .map(|exception| exception.owner)
        .filter(|owner| *owner != INWARD_MOVE)
        .collect();
    assert!(keys.is_sorted_by(|left, right| left < right), "{keys:?}");
    assert_eq!(other_owners, BTreeSet::new());
}

/// Oracle: `Policy` is adapter-owned by construction of the fixture crate,
/// and nothing is listed, so the one observed import is the whole refusal.
#[test]
fn a_governed_module_naming_an_adapter_item_is_refused_when_nothing_is_listed() {
    let store = "use crate::adapters::policy::Policy;\n";
    let observed = observed_adapter_imports(&crate_with(&[("src/store.rs", store)]));
    assert_eq!(
        observed.map(|imports| admit(&imports, &[])),
        Ok(Err(ImportDirectionError::ExceptionsDisagree {
            unlisted: vec![import("src/store.rs", "Policy")],
            stale: Vec::new(),
        }))
    );
}
