//! Golden laws: the typed value and the committed bytes state one record.

use super::{
    ArchitectureWitness, CLEAN, EXCEPTION, Law, LimitationKind, VIOLATION, clean_witness,
    exception_witness, violation_witness, zoo_limitations,
};

#[test]
fn the_clean_witness_encodes_to_its_committed_bytes() -> Law {
    assert_eq!(
        String::from_utf8(clean_witness()?.to_canonical_json())?,
        std::str::from_utf8(CLEAN)?
    );
    Ok(())
}

#[test]
fn the_violation_witness_encodes_to_its_committed_bytes() -> Law {
    assert_eq!(
        String::from_utf8(violation_witness()?.to_canonical_json())?,
        std::str::from_utf8(VIOLATION)?
    );
    Ok(())
}

#[test]
fn the_exception_witness_encodes_to_its_committed_bytes() -> Law {
    assert_eq!(
        String::from_utf8(exception_witness()?.to_canonical_json())?,
        std::str::from_utf8(EXCEPTION)?
    );
    Ok(())
}

#[test]
fn the_clean_fixture_decodes_to_its_typed_value() -> Law {
    assert_eq!(ArchitectureWitness::decode(CLEAN), Ok(clean_witness()?));
    Ok(())
}

#[test]
fn the_violation_fixture_decodes_to_its_typed_value() -> Law {
    assert_eq!(
        ArchitectureWitness::decode(VIOLATION),
        Ok(violation_witness()?)
    );
    Ok(())
}

#[test]
fn the_exception_fixture_decodes_to_its_typed_value() -> Law {
    assert_eq!(
        ArchitectureWitness::decode(EXCEPTION),
        Ok(exception_witness()?)
    );
    Ok(())
}

/// Oracle: the counts the architecture zoo's README and the changelog state
/// for the resolver, 17 silent passes and 5 false reports.
#[test]
fn a_resolver_witness_carries_the_zoo_limitations_of_both_kinds() -> Law {
    let limitations = zoo_limitations()?;
    let count = |kind| {
        limitations
            .iter()
            .filter(|limitation| limitation.kind() == kind)
            .count()
    };
    assert_eq!(
        (
            count(LimitationKind::CannotEnforce),
            count(LimitationKind::FalselyReports)
        ),
        (17, 5)
    );
    assert_eq!(
        ArchitectureWitness::decode(CLEAN)?
            .findings()
            .known_limitations,
        limitations
    );
    Ok(())
}
