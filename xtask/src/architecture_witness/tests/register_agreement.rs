//! Register laws: a witness's exceptions are entries of its policy's
//! register, and no register or witness holds two entries for one scope.

use std::collections::BTreeSet;

use super::super::{
    ArchitecturePolicy, ArchitectureWitness, ExceptionEntry, PolicyError, PolicyParts, TreeState,
    WitnessDecodeError, WitnessError, WitnessFindings,
};
use super::mutation::{only_offset, replaced};
use super::{EXCEPTION, Law, exception_parts, fixture_exception, main_parts, witness};

/// The fixture's entry with another owner: the same scope, another entry.
fn same_scope_other_owner() -> Result<ExceptionEntry, WitnessError> {
    ExceptionEntry::new(
        "src/store/reference_port_tests.rs",
        "ReferenceStore",
        "git-stunts",
        "flyingrobots/keep#255",
        "docs/adr/0004-hexagonal-boundary-architecture.md",
    )
}

fn fixture_scope_repeated() -> WitnessError {
    WitnessError::ExceptionScopeRepeated {
        file: "src/store/reference_port_tests.rs".to_owned(),
        name: "ReferenceStore".to_owned(),
    }
}

#[test]
fn a_witness_that_used_an_exception_outside_its_register_is_refused() -> Law {
    let findings = WitnessFindings {
        exceptions_used: BTreeSet::from([fixture_exception()?]),
        ..WitnessFindings::default()
    };
    let refused = witness(TreeState::Clean, "0.0.0", main_parts(), findings)
        .map_err(|error| error.to_string());
    assert_eq!(
        refused,
        Err(WitnessError::ExceptionNotInRegister {
            file: "src/store/reference_port_tests.rs".to_owned(),
            name: "ReferenceStore".to_owned()
        }
        .to_string())
    );
    Ok(())
}

/// An entry that differs from the register's only in its owner is not the
/// register's entry.
#[test]
fn a_witness_that_changed_a_register_entry_is_refused() -> Law {
    let findings = WitnessFindings {
        exceptions_used: BTreeSet::from([same_scope_other_owner()?]),
        ..WitnessFindings::default()
    };
    let refused = witness(TreeState::Clean, "0.0.0", exception_parts()?, findings)
        .map_err(|error| error.to_string());
    assert_eq!(
        refused,
        Err(WitnessError::ExceptionNotInRegister {
            file: "src/store/reference_port_tests.rs".to_owned(),
            name: "ReferenceStore".to_owned()
        }
        .to_string())
    );
    Ok(())
}

#[test]
fn a_register_with_two_entries_for_one_scope_is_refused() -> Law {
    let refused = ArchitecturePolicy::new(PolicyParts {
        exceptions: BTreeSet::from([fixture_exception()?, same_scope_other_owner()?]),
        exception_ceiling: 2,
        ..main_parts()
    });
    assert_eq!(refused, Err(PolicyError::Invalid(fixture_scope_repeated())));
    Ok(())
}

/// The second entry sorts after the first, so the array is in order and
/// only the scope law refuses it.
#[test]
fn a_decoded_witness_with_two_exceptions_for_one_scope_is_refused() -> Law {
    let owner = b"\"owner\":\"flyingrobots\",\"retirement_issue\":\"flyingrobots/keep#255\"}";
    let twice = b"\"owner\":\"flyingrobots\",\"retirement_issue\":\"flyingrobots/keep#255\"},{\"approving_adr\":\"docs/adr/0004-hexagonal-boundary-architecture.md\",\"file\":\"src/store/reference_port_tests.rs\",\"name\":\"ReferenceStore\",\"owner\":\"git-stunts\",\"retirement_issue\":\"flyingrobots/keep#255\"}";
    let offset = only_offset(EXCEPTION, owner)?;
    let mutated = replaced(EXCEPTION, offset, owner.len(), twice)?;
    assert_eq!(
        ArchitectureWitness::decode(&mutated),
        Err(WitnessDecodeError::Invalid(fixture_scope_repeated()))
    );
    Ok(())
}
