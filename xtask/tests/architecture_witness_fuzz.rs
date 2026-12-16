//! Integration laws for the Architecture Witness fuzz boundary.
//!
//! The fuzz target reaches the decoder through this public path with only
//! the `architecture-witness-fuzz` feature, so these laws use nothing else.

#![cfg(feature = "architecture-witness-fuzz")]

use xtask::architecture_witness::{
    ArchitectureWitness, CanonicalJsonError, WITNESS_MAXIMUM_BYTES, WitnessDecodeError,
};

const CLEAN: &[u8] = include_bytes!("../../conformance/architecture-witness/v1/clean.witness.json");

#[test]
fn the_fuzz_boundary_admits_a_golden_witness_and_reencodes_it_exactly()
-> Result<(), WitnessDecodeError> {
    let witness = ArchitectureWitness::decode(CLEAN)?;
    assert_eq!(witness.to_canonical_json(), CLEAN);
    Ok(())
}

#[test]
fn the_fuzz_boundary_refuses_a_duplicate_member_by_name() {
    let duplicated =
        br#"{"format":"keep.architecture.witness","format":"keep.architecture.witness"}"#;
    assert_eq!(
        ArchitectureWitness::decode(duplicated),
        Err(WitnessDecodeError::Json(
            CanonicalJsonError::MemberDuplicated {
                offset: 38,
                name: "format".to_owned()
            }
        ))
    );
}

#[test]
fn the_fuzz_boundary_refuses_input_over_the_size_bound() {
    let observed = WITNESS_MAXIMUM_BYTES.saturating_add(1);
    assert_eq!(
        ArchitectureWitness::decode(&vec![b'['; observed]),
        Err(WitnessDecodeError::ExceedsMaximum {
            maximum: WITNESS_MAXIMUM_BYTES,
            observed
        })
    );
}

#[test]
fn the_fuzz_boundary_refuses_nesting_over_the_depth_bound() {
    assert_eq!(
        ArchitectureWitness::decode(b"[[[["),
        Err(WitnessDecodeError::Json(
            CanonicalJsonError::DepthExceeded {
                offset: 3,
                maximum: 3
            }
        ))
    );
}
