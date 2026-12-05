//! This module owns the laws for one architectural exception record.
//!
//! Oracle: the ruling of 2026-12-05 (idea 5) and flyingrobots/keep#285 state
//! the required fields and their forms; each expected refusal is written by
//! hand from that statement. Every case changes one field of a record the
//! first law shows is admitted, so the refusal can only come from that field.
//!
//! A record that omits a field is not a case here because it does not
//! compile: the struct has no default and no constructor.

use std::collections::BTreeSet;

use super::{ArchitecturalException, ExceptionRecordError, ExceptionRecordRefusal, ExceptionScope};

const APPROVING_ADR: &str = "docs/adr/0004-hexagonal-boundary-architecture.md";

const WELL_FORMED: ArchitecturalException = ArchitecturalException {
    scope: ExceptionScope {
        file: "src/store/port.rs",
        name: "RangeReadError",
    },
    owner: "flyingrobots",
    rationale: "the port still returns the adapter's read error",
    retirement_issue: "flyingrobots/keep#236",
    approving_adr: APPROVING_ADR,
};

fn present(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

fn refused(
    exception: ArchitecturalException,
    refusal: ExceptionRecordRefusal,
) -> Result<(), ExceptionRecordError> {
    Err(ExceptionRecordError { exception, refusal })
}

fn scoped(file: &'static str, name: &'static str) -> ArchitecturalException {
    ArchitecturalException {
        scope: ExceptionScope { file, name },
        ..WELL_FORMED
    }
}

#[test]
fn a_record_with_every_field_well_formed_and_its_decision_record_present_is_admitted() {
    assert_eq!(WELL_FORMED.admit(&present(&[APPROVING_ADR])), Ok(()));
}

#[test]
fn a_record_with_an_empty_rationale_is_refused() {
    let exception = ArchitecturalException {
        rationale: "",
        ..WELL_FORMED
    };
    assert_eq!(
        exception.admit(&present(&[APPROVING_ADR])),
        refused(exception, ExceptionRecordRefusal::RationaleMissing)
    );
}

#[test]
fn a_record_whose_rationale_is_only_whitespace_is_refused() {
    let exception = ArchitecturalException {
        rationale: " \t\n",
        ..WELL_FORMED
    };
    assert_eq!(
        exception.admit(&present(&[APPROVING_ADR])),
        refused(exception, ExceptionRecordRefusal::RationaleMissing)
    );
}

#[test]
fn a_scope_that_names_a_directory_is_refused() {
    let exception = scoped("src/store", "RangeReadError");
    assert_eq!(
        exception.admit(&present(&[APPROVING_ADR])),
        refused(exception, ExceptionRecordRefusal::ScopeNotOneFile)
    );
}

#[test]
fn a_scope_whose_file_is_a_pattern_is_refused() {
    let exception = scoped("src/store/*.rs", "RangeReadError");
    assert_eq!(
        exception.admit(&present(&[APPROVING_ADR])),
        refused(exception, ExceptionRecordRefusal::ScopeNotOneFile)
    );
}

#[test]
fn a_scope_that_covers_every_name_in_its_file_is_refused() {
    let exception = scoped("src/store/port.rs", "*");
    assert_eq!(
        exception.admit(&present(&[APPROVING_ADR])),
        refused(exception, ExceptionRecordRefusal::ScopeNotOneName)
    );
}

#[test]
fn a_scope_that_lists_two_names_is_refused() {
    let exception = scoped("src/store/port.rs", "RangeReadError, ReconstructionError");
    assert_eq!(
        exception.admit(&present(&[APPROVING_ADR])),
        refused(exception, ExceptionRecordRefusal::ScopeNotOneName)
    );
}

#[test]
fn a_scope_whose_name_is_a_module_path_is_refused() {
    let exception = scoped("src/store/port.rs", "adapters::RangeReadError");
    assert_eq!(
        exception.admit(&present(&[APPROVING_ADR])),
        refused(exception, ExceptionRecordRefusal::ScopeNotOneName)
    );
}

#[test]
fn a_record_with_no_owner_is_refused() {
    let exception = ArchitecturalException {
        owner: "",
        ..WELL_FORMED
    };
    assert_eq!(
        exception.admit(&present(&[APPROVING_ADR])),
        refused(exception, ExceptionRecordRefusal::OwnerNotALogin)
    );
}

#[test]
fn a_retirement_issue_written_as_a_bare_number_is_refused() {
    let exception = ArchitecturalException {
        retirement_issue: "#236",
        ..WELL_FORMED
    };
    assert_eq!(
        exception.admit(&present(&[APPROVING_ADR])),
        refused(exception, ExceptionRecordRefusal::RetirementIssueMalformed)
    );
}

#[test]
fn a_retirement_issue_that_names_a_repository_and_no_issue_is_refused() {
    let exception = ArchitecturalException {
        retirement_issue: "flyingrobots/keep",
        ..WELL_FORMED
    };
    assert_eq!(
        exception.admit(&present(&[APPROVING_ADR])),
        refused(exception, ExceptionRecordRefusal::RetirementIssueMalformed)
    );
}

#[test]
fn a_decision_record_that_exists_outside_the_decision_record_directory_is_refused() {
    let elsewhere = "docs/architecture/0004-hexagonal-boundary-architecture.md";
    let exception = ArchitecturalException {
        approving_adr: elsewhere,
        ..WELL_FORMED
    };
    assert_eq!(
        exception.admit(&present(&[elsewhere])),
        refused(exception, ExceptionRecordRefusal::DecisionRecordMisplaced)
    );
}

#[test]
fn a_file_in_the_decision_record_directory_that_is_not_a_numbered_record_is_refused() {
    let index = "docs/adr/README.md";
    let exception = ArchitecturalException {
        approving_adr: index,
        ..WELL_FORMED
    };
    assert_eq!(
        exception.admit(&present(&[index])),
        refused(exception, ExceptionRecordRefusal::DecisionRecordMisplaced)
    );
}

#[test]
fn a_decision_record_the_repository_does_not_hold_is_refused() {
    let other = "docs/adr/0001-exact-logical-byte-identity.md";
    assert_eq!(
        WELL_FORMED.admit(&present(&[other])),
        refused(WELL_FORMED, ExceptionRecordRefusal::DecisionRecordMissing)
    );
}

#[test]
fn the_missing_rationale_diagnostic_names_the_scope() {
    let error = ExceptionRecordError {
        exception: WELL_FORMED,
        refusal: ExceptionRecordRefusal::RationaleMissing,
    };
    assert_eq!(
        error.to_string(),
        "architectural exception for `RangeReadError` in `src/store/port.rs` \
         states no rationale"
    );
}

#[test]
fn the_missing_decision_record_diagnostic_names_the_path() {
    let error = ExceptionRecordError {
        exception: WELL_FORMED,
        refusal: ExceptionRecordRefusal::DecisionRecordMissing,
    };
    assert_eq!(
        error.to_string(),
        "architectural exception for `RangeReadError` in `src/store/port.rs` \
         names the decision record `docs/adr/0004-hexagonal-boundary-architecture.md`, \
         which the repository does not hold"
    );
}
