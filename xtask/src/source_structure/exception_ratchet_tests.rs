//! This module owns the laws for the exception ratchet.
//!
//! Oracle: the ruling of 2026-12-05 (idea 5): the count of architectural
//! exceptions may fall and may not rise without an approved decision record.
//! Each expected refusal is written by hand. The test-local registers are
//! built from one record that `architectural_exception_tests.rs` shows is
//! admitted, so a refusal comes from the ceiling, the order or the one field
//! a case changes.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use super::super::architectural_exception::{
    ArchitecturalException, ExceptionRecordError, ExceptionRecordRefusal, ExceptionScope,
    is_decision_record_path,
};
use super::super::exception_register::ARCHITECTURAL_EXCEPTIONS;
use super::super::source_inventory::select;
use super::{EXCEPTION_CEILING, ExceptionRatchetError, decision_records, hold};
use crate::git_inventory::GitPath;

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

fn approved() -> BTreeSet<String> {
    BTreeSet::from([APPROVING_ADR.to_owned()])
}

/// The numbered decision records in the checkout this test was built from.
fn committed_decision_records() -> io::Result<BTreeSet<String>> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/adr");
    let mut records = BTreeSet::new();
    for entry in std::fs::read_dir(directory)? {
        let name = entry?.file_name();
        records.extend(
            name.to_str()
                .map(|name| format!("docs/adr/{name}"))
                .filter(|path| is_decision_record_path(path)),
        );
    }
    Ok(records)
}

/// The committed register is the subject. Its decision records are read
/// from the checkout, and the hexagonal-boundary record is required among
/// them so an empty or misread directory cannot pass as a witness.
#[test]
fn the_committed_register_is_held_by_its_hand_written_ceiling() -> io::Result<()> {
    let records = committed_decision_records()?;
    assert!(records.contains(APPROVING_ADR), "{records:?}");
    assert_eq!(
        hold(ARCHITECTURAL_EXCEPTIONS, EXCEPTION_CEILING, &records),
        Ok(())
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
    assert_eq!(hold(&[RANGE_READ], 1, &approved()), Ok(()));
}

#[test]
fn a_raised_ceiling_refuses_an_exception_whose_decision_record_is_absent() {
    assert_eq!(
        hold(&[RANGE_READ], 1, &BTreeSet::new()),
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
    assert_eq!(hold(&[RANGE_READ, RECONSTRUCTION], 2, &approved()), Ok(()));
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

#[test]
fn the_exceeded_ceiling_diagnostic_states_the_count_and_the_ceiling() {
    let error = ExceptionRatchetError::CeilingExceeded {
        ceiling: 0,
        listed: 1,
    };
    assert_eq!(
        error.to_string(),
        "architectural exception count is 1, above its ceiling of 0; the count may \
         not rise without an approved decision record and a ceiling raised by hand \
         in the same change"
    );
}

#[test]
fn the_unlowered_ceiling_diagnostic_states_the_count_to_lower_it_to() {
    let error = ExceptionRatchetError::CeilingNotLowered {
        ceiling: 2,
        listed: 1,
    };
    assert_eq!(
        error.to_string(),
        "architectural exception count is 1, below its ceiling of 2; lower the \
         ceiling to 1 in the same change"
    );
}

#[test]
fn the_order_diagnostic_names_both_neighbours() {
    let error = ExceptionRatchetError::OutOfOrder {
        earlier: RECONSTRUCTION.scope,
        later: RANGE_READ.scope,
    };
    assert_eq!(
        error.to_string(),
        "architectural exception register is not strictly sorted by file and name: \
         `ReconstructionError` in `src/store/port.rs` is listed directly before \
         `RangeReadError` in `src/store/port.rs`"
    );
}

/// Oracle: of the four inventoried paths, only the first is a numbered
/// record directly in `docs/adr`. The directory's index, a record under a
/// subdirectory and a page elsewhere must not satisfy an approving record.
#[test]
fn only_numbered_records_in_the_decision_record_directory_are_harvested() {
    let inventoried = [
        APPROVING_ADR,
        "docs/adr/README.md",
        "docs/adr/drafts/0099-unreviewed.md",
        "docs/architecture/0004-hexagonal-boundary-architecture.md",
    ];
    let present = inventoried
        .iter()
        .map(|path| GitPath::new(path.as_bytes().to_vec()))
        .collect();
    let inventory = select(&present, &BTreeSet::new());
    assert_eq!(
        inventory
            .map(|inventory| decision_records(&inventory.executable_candidates))
            .map_err(|error| error.to_string()),
        Ok(approved())
    );
}
