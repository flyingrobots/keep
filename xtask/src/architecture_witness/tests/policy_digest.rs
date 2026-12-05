//! Policy laws: the preimage and digest are the committed bytes, and a
//! policy outside its bounds is refused.

use std::error::Error;

use crate::protocol_admission::{EmptyHex, decode_lower_hex};

use super::super::{ArchitecturePolicy, PolicyError, PolicyParts, WitnessError};
use super::{Law, exception_parts, main_parts};

const MAIN_PREIMAGE: &str =
    include_str!("../../../../conformance/architecture-witness/v1/main-policy.preimage.hex");
const MAIN_DIGEST: &str =
    include_str!("../../../../conformance/architecture-witness/v1/main-policy.digest");
const EXCEPTION_PREIMAGE: &str =
    include_str!("../../../../conformance/architecture-witness/v1/exception-policy.preimage.hex");
const EXCEPTION_DIGEST: &str =
    include_str!("../../../../conformance/architecture-witness/v1/exception-policy.digest");

fn committed_bytes(hex: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(decode_lower_hex(
        hex.trim_end_matches('\n'),
        4_096,
        EmptyHex::Refuse,
    )?)
}

/// Oracle: the preimage was assembled by hand from the format page's layout.
#[test]
fn the_main_policy_preimage_is_the_committed_bytes() -> Law {
    let policy = ArchitecturePolicy::new(main_parts())?;
    assert_eq!(policy.preimage(), committed_bytes(MAIN_PREIMAGE)?);
    Ok(())
}

/// Oracle: `b3sum` 1.8.5 over the hand-assembled preimage.
#[test]
fn the_main_policy_digest_is_the_committed_golden_value() -> Law {
    let policy = ArchitecturePolicy::new(main_parts())?;
    assert_eq!(policy.digest().as_hex(), MAIN_DIGEST.trim_end_matches('\n'));
    Ok(())
}

#[test]
fn a_policy_with_a_register_entry_has_its_committed_preimage() -> Law {
    let policy = ArchitecturePolicy::new(exception_parts()?)?;
    assert_eq!(policy.preimage(), committed_bytes(EXCEPTION_PREIMAGE)?);
    Ok(())
}

#[test]
fn a_policy_with_a_register_entry_has_its_committed_digest() -> Law {
    let policy = ArchitecturePolicy::new(exception_parts()?)?;
    assert_eq!(
        policy.digest().as_hex(),
        EXCEPTION_DIGEST.trim_end_matches('\n')
    );
    Ok(())
}

/// The order a caller lists governed modules in is not a policy input.
#[test]
fn the_digest_ignores_the_order_governed_modules_are_listed_in() -> Law {
    let reordered = ArchitecturePolicy::new(PolicyParts {
        governed_modules: &["store", "authenticated_read", "pipeline"],
        ..main_parts()
    })?;
    assert_eq!(reordered, ArchitecturePolicy::new(main_parts())?);
    Ok(())
}

#[test]
fn a_policy_that_governs_no_module_is_refused() {
    let refused = ArchitecturePolicy::new(PolicyParts {
        governed_modules: &[],
        ..main_parts()
    });
    assert_eq!(
        refused,
        Err(PolicyError::Invalid(WitnessError::GovernedModulesEmpty))
    );
}

#[test]
fn a_policy_that_governs_one_module_twice_is_refused() {
    let refused = ArchitecturePolicy::new(PolicyParts {
        governed_modules: &["store", "store"],
        ..main_parts()
    });
    assert_eq!(
        refused,
        Err(PolicyError::GovernedModuleRepeated {
            module: "store".to_owned()
        })
    );
}

#[test]
fn a_register_above_its_ceiling_is_refused() -> Law {
    let refused = ArchitecturePolicy::new(PolicyParts {
        exception_ceiling: 0,
        ..exception_parts()?
    });
    assert_eq!(
        refused,
        Err(PolicyError::ExceptionCeilingExceeded {
            ceiling: 0,
            observed: 1
        })
    );
    Ok(())
}
