//! This module owns the laws for one architectural exception record.
//!
//! Oracle: the ruling of 2026-12-05 (idea 5) and flyingrobots/keep#285 state
//! the required fields and their forms; each expected refusal is written by
//! hand from that statement. Every case changes one field of a record the
//! first law shows is admitted, so the refusal can only come from that field.
//!
//! A record that omits a field is not a case here because it does not
//! compile: the struct has no default and no constructor.

use std::collections::BTreeMap;

use super::super::decision_record::DecisionRecords;
use super::super::exception_record_error::{ExceptionRecordError, ExceptionRecordRefusal};
use super::{ArchitecturalException, ExceptionScope};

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

/// Text that names the scope of `WELL_FORMED`, and no other.
const NAMING_TEXT: &str = "`src/store/port.rs` may name `RangeReadError` until #236.\n";

/// One record at `path` holding `text`.
fn record(path: &str, text: &str) -> DecisionRecords {
    DecisionRecords::from_texts(BTreeMap::from([(path.to_owned(), text.to_owned())]))
}

/// The cited record, naming the scope of `WELL_FORMED`.
fn approved() -> DecisionRecords {
    record(APPROVING_ADR, NAMING_TEXT)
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
    assert_eq!(WELL_FORMED.admit(&approved()), Ok(()));
}

#[test]
fn a_record_with_an_empty_rationale_is_refused() {
    let exception = ArchitecturalException {
        rationale: "",
        ..WELL_FORMED
    };
    assert_eq!(
        exception.admit(&approved()),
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
        exception.admit(&approved()),
        refused(exception, ExceptionRecordRefusal::RationaleMissing)
    );
}

#[test]
fn a_scope_that_names_a_directory_is_refused() {
    let exception = scoped("src/store", "RangeReadError");
    assert_eq!(
        exception.admit(&approved()),
        refused(exception, ExceptionRecordRefusal::ScopeNotOneFile)
    );
}

#[test]
fn a_scope_whose_file_is_a_pattern_is_refused() {
    let exception = scoped("src/store/*.rs", "RangeReadError");
    assert_eq!(
        exception.admit(&approved()),
        refused(exception, ExceptionRecordRefusal::ScopeNotOneFile)
    );
}

#[test]
fn a_scope_that_covers_every_name_in_its_file_is_refused() {
    let exception = scoped("src/store/port.rs", "*");
    assert_eq!(
        exception.admit(&approved()),
        refused(exception, ExceptionRecordRefusal::ScopeNotOneName)
    );
}

#[test]
fn a_scope_that_lists_two_names_is_refused() {
    let exception = scoped("src/store/port.rs", "RangeReadError, ReconstructionError");
    assert_eq!(
        exception.admit(&approved()),
        refused(exception, ExceptionRecordRefusal::ScopeNotOneName)
    );
}

#[test]
fn a_scope_whose_name_is_a_module_path_is_refused() {
    let exception = scoped("src/store/port.rs", "adapters::RangeReadError");
    assert_eq!(
        exception.admit(&approved()),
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
        exception.admit(&approved()),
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
        exception.admit(&approved()),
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
        exception.admit(&approved()),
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
        exception.admit(&record(elsewhere, NAMING_TEXT)),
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
        exception.admit(&record(index, NAMING_TEXT)),
        refused(exception, ExceptionRecordRefusal::DecisionRecordMisplaced)
    );
}

#[test]
fn a_decision_record_the_repository_does_not_hold_is_refused() {
    let other = "docs/adr/0001-exact-logical-byte-identity.md";
    assert_eq!(
        WELL_FORMED.admit(&record(other, NAMING_TEXT)),
        refused(WELL_FORMED, ExceptionRecordRefusal::DecisionRecordMissing)
    );
}

#[test]
fn an_entry_whose_decision_record_names_neither_its_file_nor_its_name_is_refused() {
    let unrelated = record(APPROVING_ADR, "Keep separates identity from storage.\n");
    assert_eq!(
        WELL_FORMED.admit(&unrelated),
        refused(WELL_FORMED, ExceptionRecordRefusal::DecisionRecordOmitsFile)
    );
}

#[test]
fn an_entry_whose_decision_record_names_its_file_and_not_its_name_is_refused() {
    let other_name = record(
        APPROVING_ADR,
        "`src/store/port.rs` may name `ReconstructionError`.\n",
    );
    assert_eq!(
        WELL_FORMED.admit(&other_name),
        refused(WELL_FORMED, ExceptionRecordRefusal::DecisionRecordOmitsName)
    );
}

/// The swap: the record still names the scope it approved, and the entry
/// now covers another name in the same file.
#[test]
fn an_entry_swapped_to_a_scope_its_decision_record_does_not_name_is_refused() {
    let swapped = scoped("src/store/port.rs", "ReconstructionError");
    assert_eq!(
        swapped.admit(&approved()),
        refused(swapped, ExceptionRecordRefusal::DecisionRecordOmitsName)
    );
}

#[test]
fn the_missing_rationale_diagnostic_names_the_scope_and_the_file_to_edit() {
    let error = ExceptionRecordError {
        exception: WELL_FORMED,
        refusal: ExceptionRecordRefusal::RationaleMissing,
    };
    assert_eq!(
        error.to_string(),
        "architectural exception for `RangeReadError` in `src/store/port.rs` \
         states no rationale; edit the entry in \
         `xtask/src/source_structure/exception_register.rs`"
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
         cites the decision record `docs/adr/0004-hexagonal-boundary-architecture.md`, \
         which the repository does not hold; edit the entry in \
         `xtask/src/source_structure/exception_register.rs`"
    );
}

#[test]
fn the_unnamed_scope_diagnostic_states_the_record_the_file_and_the_name() {
    let error = ExceptionRecordError {
        exception: WELL_FORMED,
        refusal: ExceptionRecordRefusal::DecisionRecordOmitsName,
    };
    assert_eq!(
        error.to_string(),
        "architectural exception for `RangeReadError` in `src/store/port.rs` \
         cites the decision record `docs/adr/0004-hexagonal-boundary-architecture.md`, \
         which does not name that item in backticks; edit the entry in \
         `xtask/src/source_structure/exception_register.rs`"
    );
}

/// The reviewer's cross-pairing, as an entry: record and ceiling untouched,
/// the entry moved to a file and a name the record pairs with others.
#[test]
fn an_entry_that_pairs_a_file_and_a_name_its_record_names_on_different_lines_is_refused() {
    let granted = record(
        APPROVING_ADR,
        "- `src/store/limits.rs` may name `RangeReadError`.\n\
         - `src/store/reads.rs` may name `ReconstructionError`.\n",
    );
    let crossed = scoped("src/store/reads.rs", "RangeReadError");
    assert_eq!(
        crossed.admit(&granted),
        refused(crossed, ExceptionRecordRefusal::DecisionRecordSplitsScope)
    );
}

#[test]
fn an_entry_whose_record_names_its_file_and_its_name_on_one_line_is_admitted() {
    let granted = record(
        APPROVING_ADR,
        "- `src/store/limits.rs` may name `RangeReadError`.\n\
         - `src/store/reads.rs` may name `ReconstructionError`.\n",
    );
    let paired = scoped("src/store/reads.rs", "ReconstructionError");
    assert_eq!(paired.admit(&granted), Ok(()));
}

#[test]
fn the_split_scope_diagnostic_says_the_record_must_name_both_on_one_line() {
    let error = ExceptionRecordError {
        exception: WELL_FORMED,
        refusal: ExceptionRecordRefusal::DecisionRecordSplitsScope,
    };
    assert_eq!(
        error.to_string(),
        "architectural exception for `RangeReadError` in `src/store/port.rs` \
         cites the decision record `docs/adr/0004-hexagonal-boundary-architecture.md`, \
         which must name that file and that item in backticks on one line; edit the \
         entry in `xtask/src/source_structure/exception_register.rs`"
    );
}
