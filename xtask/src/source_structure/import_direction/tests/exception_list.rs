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

/// Oracle: the four types flyingrobots/keep#236 moves inward, and the 13
/// file-and-name pairs the law observed on `main` when it landed.
#[test]
fn the_exception_list_holds_only_the_landing_violations() {
    let admitted_names = [
        "LayoutDecodePolicy",
        "LayoutEncodeError",
        "RangeReadError",
        "ReconstructionError",
    ];
    let keys: Vec<(&str, &str)> = IMPORT_EXCEPTIONS
        .iter()
        .map(|exception| (exception.file, exception.name))
        .collect();
    assert!(
        keys.len() <= 13,
        "the exception list grew to {}",
        keys.len()
    );
    assert!(keys.is_sorted_by(|left, right| left < right), "{keys:?}");
    assert!(
        IMPORT_EXCEPTIONS
            .iter()
            .all(|exception| exception.owner == "flyingrobots/keep#236"
                && admitted_names.contains(&exception.name)),
        "{IMPORT_EXCEPTIONS:?}"
    );
}
