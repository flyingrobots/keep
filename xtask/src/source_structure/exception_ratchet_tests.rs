//! This module owns the laws for the exception ratchet.
//!
//! Oracle: the ruling of 2026-12-05 (idea 5): the count of architectural
//! exceptions may fall and may not rise without an approved decision record.
//! Each expected refusal is written by hand. The test-local registers are
//! built from one record that `architectural_exception_tests.rs` shows is
//! admitted, so a refusal comes from the ceiling, the order or the one field
//! a case changes.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use super::super::architectural_exception::{ArchitecturalException, ExceptionScope};
use super::super::decision_record::{DecisionRecords, is_decision_record_path};
use super::super::exception_record_error::{ExceptionRecordError, ExceptionRecordRefusal};
use super::super::exception_register::ARCHITECTURAL_EXCEPTIONS;
use super::{AdmittedRegister, EXCEPTION_CEILING, ExceptionRatchetError, hold};

const APPROVING_ADR: &str = "docs/adr/0004-hexagonal-boundary-architecture.md";

const RANGE_READ: ArchitecturalException = ArchitecturalException {
    scope: ExceptionScope {
        file: "src/store/port.rs",
        name: "RangeReadError",
    },
    owner: "flyingrobots",
    rationale: "the port still returns the adapter's read error",
    retirement_issue: "flyingrobots/keep#236",
    approving_adr: APPROVING_ADR,
};

const RECONSTRUCTION: ArchitecturalException = ArchitecturalException {
    scope: ExceptionScope {
        file: "src/store/port.rs",
        name: "ReconstructionError",
    },
    ..RANGE_READ
};

/// The cited record, naming both fixture scopes.
fn approved() -> DecisionRecords {
    let text = "`src/store/port.rs` may name `RangeReadError` and `ReconstructionError`.\n";
    DecisionRecords::from_texts(BTreeMap::from([(
        APPROVING_ADR.to_owned(),
        text.to_owned(),
    )]))
}

/// What an admitted register holds, for comparison with a hand-written list.
fn entries(
    held: Result<AdmittedRegister<'_>, ExceptionRatchetError>,
) -> Result<Vec<ArchitecturalException>, ExceptionRatchetError> {
    held.map(|register| register.exceptions().to_vec())
}

/// The numbered decision records in the checkout this test was built from.
fn committed_decision_records() -> io::Result<BTreeMap<String, String>> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/adr");
    let mut records = BTreeMap::new();
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        let path = name.to_str().map(|name| format!("docs/adr/{name}"));
        if let Some(path) = path.filter(|path| is_decision_record_path(path)) {
            records.insert(path, std::fs::read_to_string(entry.path())?);
        }
    }
    Ok(records)
}

/// The committed register is the subject. Its decision records are read
/// from the checkout, and the hexagonal-boundary record is required among
/// them so an empty or misread directory cannot pass as a witness.
#[test]
fn the_committed_register_is_held_by_its_hand_written_ceiling() -> io::Result<()> {
    let records = committed_decision_records()?;
    assert!(records.contains_key(APPROVING_ADR), "{:?}", records.keys());
    let records = DecisionRecords::from_texts(records);
    assert_eq!(
        entries(hold(ARCHITECTURAL_EXCEPTIONS, EXCEPTION_CEILING, &records)),
        Ok(Vec::new())
    );
    Ok(())
}

#[test]
fn one_well_formed_exception_exceeds_a_ceiling_of_zero() {
    assert_eq!(
        hold(&[RANGE_READ], 0, &approved()),
        Err(ExceptionRatchetError::CeilingExceeded {
            ceiling: 0,
            listed: 1,
        })
    );
}

#[test]
fn a_raised_ceiling_admits_a_well_formed_exception_whose_decision_record_is_present() {
    assert_eq!(
        entries(hold(&[RANGE_READ], 1, &approved())),
        Ok(vec![RANGE_READ])
    );
}

#[test]
fn a_raised_ceiling_refuses_an_exception_whose_decision_record_is_absent() {
    assert_eq!(
        hold(&[RANGE_READ], 1, &DecisionRecords::default()),
        Err(ExceptionRatchetError::Record(ExceptionRecordError {
            exception: RANGE_READ,
            refusal: ExceptionRecordRefusal::DecisionRecordMissing,
        }))
    );
}

#[test]
fn a_ceiling_left_above_a_shrunken_register_is_refused() {
    assert_eq!(
        hold(&[RANGE_READ], 2, &approved()),
        Err(ExceptionRatchetError::CeilingNotLowered {
            ceiling: 2,
            listed: 1,
        })
    );
}

#[test]
fn a_malformed_record_after_a_well_formed_one_is_refused() {
    let unexplained = ArchitecturalException {
        rationale: "",
        ..RECONSTRUCTION
    };
    assert_eq!(
        hold(&[RANGE_READ, unexplained], 2, &approved()),
        Err(ExceptionRatchetError::Record(ExceptionRecordError {
            exception: unexplained,
            refusal: ExceptionRecordRefusal::RationaleMissing,
        }))
    );
}

#[test]
fn exceptions_in_ascending_scope_order_are_admitted() {
    assert_eq!(
        entries(hold(&[RANGE_READ, RECONSTRUCTION], 2, &approved())),
        Ok(vec![RANGE_READ, RECONSTRUCTION])
    );
}

#[test]
fn exceptions_listed_out_of_scope_order_are_refused() {
    assert_eq!(
        hold(&[RECONSTRUCTION, RANGE_READ], 2, &approved()),
        Err(ExceptionRatchetError::OutOfOrder {
            earlier: RECONSTRUCTION.scope,
            later: RANGE_READ.scope,
        })
    );
}

#[test]
fn one_scope_listed_twice_is_refused() {
    assert_eq!(
        hold(&[RANGE_READ, RANGE_READ], 2, &approved()),
        Err(ExceptionRatchetError::OutOfOrder {
            earlier: RANGE_READ.scope,
            later: RANGE_READ.scope,
        })
    );
}

/// The count stays at one and the ceiling is untouched: the entry for
/// `RangeReadError` is removed and one for `ReconstructionError` is added,
/// citing the record that names only the first.
#[test]
fn swapping_one_entry_for_another_under_an_unchanged_ceiling_is_refused() {
    let text = "`src/store/port.rs` may name `RangeReadError`.\n";
    let records = DecisionRecords::from_texts(BTreeMap::from([(
        APPROVING_ADR.to_owned(),
        text.to_owned(),
    )]));
    assert_eq!(
        hold(&[RECONSTRUCTION], 1, &records),
        Err(ExceptionRatchetError::Record(ExceptionRecordError {
            exception: RECONSTRUCTION,
            refusal: ExceptionRecordRefusal::DecisionRecordOmitsName,
        }))
    );
}

#[test]
fn the_exceeded_ceiling_diagnostic_names_both_files_to_edit() {
    let error = ExceptionRatchetError::CeilingExceeded {
        ceiling: 0,
        listed: 1,
    };
    assert_eq!(
        error.to_string(),
        "architectural exception count is 1, above its ceiling of 0; remove the added \
         entry from `xtask/src/source_structure/exception_register.rs`, or cite for it a \
         decision record that names its file and name and raise `EXCEPTION_CEILING` by \
         hand in `xtask/src/source_structure/exception_ratchet.rs`"
    );
}

#[test]
fn the_unlowered_ceiling_diagnostic_names_the_file_that_holds_the_ceiling() {
    let error = ExceptionRatchetError::CeilingNotLowered {
        ceiling: 2,
        listed: 1,
    };
    assert_eq!(
        error.to_string(),
        "architectural exception count is 1, below its ceiling of 2; lower \
         `EXCEPTION_CEILING` to 1 in `xtask/src/source_structure/exception_ratchet.rs`"
    );
}

#[test]
fn the_order_diagnostic_names_both_neighbours_and_the_register_file() {
    let error = ExceptionRatchetError::OutOfOrder {
        earlier: RECONSTRUCTION.scope,
        later: RANGE_READ.scope,
    };
    assert_eq!(
        error.to_string(),
        "architectural exception for `ReconstructionError` in `src/store/port.rs` is \
         listed directly before `RangeReadError` in `src/store/port.rs`; sort the entries \
         strictly by file and name in `xtask/src/source_structure/exception_register.rs`"
    );
}
