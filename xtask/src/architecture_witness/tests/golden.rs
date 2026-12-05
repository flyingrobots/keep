//! Golden laws: the typed value and the committed bytes state one record.

use super::super::{WitnessDecodeError, WitnessField};
use super::mutation::{only_offset, replaced};
use super::{
    ArchitectureWitness, CLEAN, ESCAPED, EXCEPTION, Law, LimitationKind, VIOLATION, clean_witness,
    escaped_witness, exception_witness, violation_witness, zoo_limitations,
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

/// Oracle: the fixture's bytes were written by hand from the format page's
/// string rule and array-order rule.
#[test]
fn the_escaped_witness_encodes_to_its_committed_bytes() -> Law {
    assert_eq!(
        String::from_utf8(escaped_witness()?.to_canonical_json())?,
        std::str::from_utf8(ESCAPED)?
    );
    Ok(())
}

#[test]
fn the_escaped_fixture_decodes_to_its_typed_value() -> Law {
    assert_eq!(ArchitectureWitness::decode(ESCAPED), Ok(escaped_witness()?));
    Ok(())
}

/// The array-order rule is UTF-8 bytes. Under UTF-16 code units the two
/// last names of the escaped fixture would be the other way round.
#[test]
fn an_array_in_utf16_order_where_utf8_order_differs_is_refused() -> Law {
    let utf8_order = "{\"file\":\"src/store/order.rs\",\"name\":\"\u{ff5e}\"},{\"file\":\"src/store/order.rs\",\"name\":\"\u{1f600}\"}";
    let utf16_order = "{\"file\":\"src/store/order.rs\",\"name\":\"\u{1f600}\"},{\"file\":\"src/store/order.rs\",\"name\":\"\u{ff5e}\"}";
    let offset = only_offset(ESCAPED, utf8_order.as_bytes())?;
    let swapped = replaced(ESCAPED, offset, utf8_order.len(), utf16_order.as_bytes())?;
    assert_eq!(
        ArchitectureWitness::decode(&swapped),
        Err(WitnessDecodeError::NotAscending {
            field: WitnessField::Violations,
            index: 2
        })
    );
    Ok(())
}
