//! Policy laws: the preimage is the committed bytes and every input moves
//! the digest.

use std::collections::BTreeSet;
use std::error::Error;

use crate::protocol_admission::{EmptyHex, decode_lower_hex};

use super::super::{
    ArchitecturePolicy, ExceptionEntry, PolicyError, PolicyParts, ResolverBounds, WitnessError,
};
use super::{Law, exception_parts, main_parts};

const MAIN_PREIMAGE: &str =
    include_str!("../../../../conformance/architecture-witness/v1/main-policy.preimage.hex");
const MAIN_DIGEST: &str =
    include_str!("../../../../conformance/architecture-witness/v1/main-policy.digest");
const EXCEPTION_PREIMAGE: &str =
    include_str!("../../../../conformance/architecture-witness/v1/exception-policy.preimage.hex");
const EXCEPTION_DIGEST: &str =
    include_str!("../../../../conformance/architecture-witness/v1/exception-policy.digest");

type Mutations = Vec<(&'static str, PolicyParts<'static>)>;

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

/// One changed copy of the base policy for each input that is not a bound
/// or a register entry.
///
/// The base is destructured without `..`, so a new policy input does not
/// compile until it is given a mutation.
fn rule_mutations() -> Mutations {
    let PolicyParts {
        mechanism: _,
        rule_version,
        source_prefix: _,
        adapter_module: _,
        governed_modules: _,
        exceptions: _,
        exception_ceiling,
        bounds: _,
    } = main_parts();
    let governed = |modules| PolicyParts {
        governed_modules: modules,
        ..main_parts()
    };
    vec![
        (
            "mechanism",
            PolicyParts {
                mechanism: "keep.import-direction.name-set",
                ..main_parts()
            },
        ),
        (
            "rule version",
            PolicyParts {
                rule_version: rule_version.saturating_add(1),
                ..main_parts()
            },
        ),
        (
            "source prefix",
            PolicyParts {
                source_prefix: "lib/",
                ..main_parts()
            },
        ),
        (
            "adapter module",
            PolicyParts {
                adapter_module: "adapter",
                ..main_parts()
            },
        ),
        (
            "exception ceiling",
            PolicyParts {
                exception_ceiling: exception_ceiling.saturating_add(1),
                ..main_parts()
            },
        ),
        (
            "governed module added",
            governed(&["authenticated_read", "pipeline", "retention", "store"]),
        ),
        (
            "governed module removed",
            governed(&["authenticated_read", "pipeline"]),
        ),
        (
            "governed module renamed",
            governed(&["authenticated_read", "pipeline", "stores"]),
        ),
    ]
}

/// A register of one entry, then that entry with each of its fields changed.
fn register_mutations() -> Result<Mutations, WitnessError> {
    let with_entry = |file, name, owner| {
        Ok(PolicyParts {
            exceptions: BTreeSet::from([ExceptionEntry::new(file, name, owner)?]),
            exception_ceiling: 1,
            ..main_parts()
        })
    };
    Ok(vec![
        (
            "exception added",
            with_entry("src/store/index.rs", "Catalog", "#1")?,
        ),
        (
            "exception file",
            with_entry("src/store/catalog.rs", "Catalog", "#1")?,
        ),
        (
            "exception name",
            with_entry("src/store/index.rs", "Segment", "#1")?,
        ),
        (
            "exception owner",
            with_entry("src/store/index.rs", "Catalog", "#2")?,
        ),
    ])
}

/// Each bound raised by one. The bounds are destructured without `..`.
fn bound_mutations() -> Mutations {
    let bounds = main_parts().bounds;
    let ResolverBounds {
        source_bytes,
        module_loads,
        resolution_depth,
        resolution_lookups,
        expanded_segments,
    } = bounds;
    let bounded = |changed| PolicyParts {
        bounds: changed,
        ..main_parts()
    };
    let raised = |bound: u64| bound.saturating_add(1);
    vec![
        (
            "source byte bound",
            bounded(ResolverBounds {
                source_bytes: raised(source_bytes),
                ..bounds
            }),
        ),
        (
            "module load bound",
            bounded(ResolverBounds {
                module_loads: raised(module_loads),
                ..bounds
            }),
        ),
        (
            "resolution depth bound",
            bounded(ResolverBounds {
                resolution_depth: raised(resolution_depth),
                ..bounds
            }),
        ),
        (
            "resolution lookup bound",
            bounded(ResolverBounds {
                resolution_lookups: raised(resolution_lookups),
                ..bounds
            }),
        ),
        (
            "expanded segment bound",
            bounded(ResolverBounds {
                expanded_segments: raised(expanded_segments),
                ..bounds
            }),
        ),
    ]
}

#[test]
fn changing_any_one_policy_input_changes_the_digest() -> Law {
    let base = ArchitecturePolicy::new(main_parts())?;
    let mut digests = BTreeSet::from([base.digest().clone()]);
    let mut mutations = rule_mutations();
    mutations.extend(register_mutations()?);
    mutations.extend(bound_mutations());
    for (input, parts) in mutations {
        let changed = ArchitecturePolicy::new(parts)?;
        assert!(
            digests.insert(changed.digest().clone()),
            "changing the {input} left the digest equal to another policy's"
        );
    }
    assert_eq!(digests.len(), 18, "17 single-input mutations and the base");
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
