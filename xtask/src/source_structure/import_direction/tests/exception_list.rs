//! This module owns the laws that hold the exception list to its observations.
//!
//! Each list reaches the law as an `AdmittedRegister`, which only the
//! exception ratchet builds, so every expected value is wrapped in the `Ok`
//! of that admission. The ratchet is not the subject here:
//! `exception_ratchet_tests.rs` owns it.

use std::collections::{BTreeMap, BTreeSet};

use super::super::super::architectural_exception::{ArchitecturalException, ExceptionScope};
use super::super::super::decision_record::DecisionRecords;
use super::super::super::exception_ratchet::{AdmittedRegister, ExceptionRatchetError, hold};
use super::super::admit;
use super::super::import_direction_error::{AdapterImport, ImportDirectionError};
use super::super::observed_adapter_imports;
use super::crate_with;

const APPROVING_ADR: &str = "docs/adr/0004-hexagonal-boundary-architecture.md";

/// One fully formed entry for the fixture crate.
const LISTED: ArchitecturalException = ArchitecturalException {
    scope: ExceptionScope {
        file: "src/reference.rs",
        name: "Policy",
    },
    owner: "flyingrobots",
    rationale: "the fixture crate names an adapter policy",
    retirement_issue: "flyingrobots/keep#236",
    approving_adr: APPROVING_ADR,
};

const ONE_LISTED: &[ArchitecturalException] = &[LISTED];

/// The register of `LISTED` alone, admitted against a record that names it.
fn one_listed() -> Result<AdmittedRegister<'static>, ExceptionRatchetError> {
    let text = "`src/reference.rs` may name `Policy`.\n".to_owned();
    let records = DecisionRecords::from_texts(BTreeMap::from([(APPROVING_ADR.to_owned(), text)]));
    hold(ONE_LISTED, 1, &records)
}

fn nothing_listed() -> Result<AdmittedRegister<'static>, ExceptionRatchetError> {
    hold(&[], 0, &DecisionRecords::default())
}

fn import(file: &str, name: &str) -> AdapterImport {
    AdapterImport {
        file: file.to_owned(),
        name: name.to_owned(),
    }
}

#[test]
fn observed_imports_that_match_the_exception_list_are_admitted() {
    let observed = BTreeSet::from([import("src/reference.rs", "Policy")]);
    assert_eq!(
        one_listed().map(|register| admit(&observed, register)),
        Ok(Ok(()))
    );
}

#[test]
fn an_import_no_exception_lists_is_refused_by_name() {
    let observed = BTreeSet::from([
        import("src/reference.rs", "Policy"),
        import("src/store.rs", "Policy"),
    ]);
    assert_eq!(
        one_listed().map(|register| admit(&observed, register)),
        Ok(Err(ImportDirectionError::ExceptionsDisagree {
            unlisted: vec![import("src/store.rs", "Policy")],
            stale: Vec::new(),
        }))
    );
}

#[test]
fn an_exception_whose_import_no_longer_occurs_is_refused_as_stale() {
    assert_eq!(
        one_listed().map(|register| admit(&BTreeSet::new(), register)),
        Ok(Err(ImportDirectionError::ExceptionsDisagree {
            unlisted: Vec::new(),
            stale: vec![LISTED],
        }))
    );
}

#[test]
fn an_exception_for_one_name_does_not_cover_another_name_in_the_same_file() {
    let observed = BTreeSet::from([import("src/reference.rs", "ReadError")]);
    assert_eq!(
        one_listed().map(|register| admit(&observed, register)),
        Ok(Err(ImportDirectionError::ExceptionsDisagree {
            unlisted: vec![import("src/reference.rs", "ReadError")],
            stale: vec![LISTED],
        }))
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
         (owner flyingrobots, retirement issue flyingrobots/keep#236, \
         decision record docs/adr/0004-hexagonal-boundary-architecture.md, \
         rationale: the fixture crate names an adapter policy)"
    );
}

/// Oracle: `Policy` is adapter-owned by construction of the fixture crate,
/// and nothing is listed, so the one observed import is the whole refusal.
#[test]
fn a_governed_module_naming_an_adapter_item_is_refused_when_nothing_is_listed() {
    let store = "use crate::adapters::policy::Policy;\n";
    let observed = observed_adapter_imports(&crate_with(&[("src/store.rs", store)]));
    assert_eq!(
        observed.map(|imports| nothing_listed().map(|register| admit(&imports, register))),
        Ok(Ok(Err(ImportDirectionError::ExceptionsDisagree {
            unlisted: vec![import("src/store.rs", "Policy")],
            stale: Vec::new(),
        })))
    );
}
