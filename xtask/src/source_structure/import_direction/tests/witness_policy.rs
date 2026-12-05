//! This module owns the law that binds the committed policy digest to the
//! resolver's own constants.
//!
//! The policy is built here from the constants the resolver runs with and
//! from nothing else: no source file is read. A change to any of them moves
//! the digest and fails this law until the golden value, the preimage
//! fixture and the format page are updated together. A change to checked
//! source cannot reach the digest, because nothing here takes source.

use std::collections::BTreeSet;
use std::error::Error;

use xtask::architecture_witness::{
    ArchitecturePolicy, ExceptionEntry, PolicyParts, ResolverBounds,
};

use super::super::crate_modules::MODULE_LOAD_BUDGET;
use super::super::name_resolution::{RESOLUTION_DEPTH_LIMIT, RESOLUTION_LOOKUP_BUDGET};
use super::super::use_tree::EXPANDED_SEGMENT_LIMIT;
use super::super::{
    ADAPTER_MODULE, CRATE_ROOT_FILE, CRATE_SOURCE_PREFIX, GOVERNED_MODULES, SOURCE_BYTE_LIMIT,
};
use crate::source_structure::exception_ratchet::EXCEPTION_CEILING;
use crate::source_structure::exception_register::ARCHITECTURAL_EXCEPTIONS;

/// Oracle: `b3sum` 1.8.5 over the hand-assembled preimage fixture.
const COMMITTED_DIGEST: &str =
    include_str!("../../../../../conformance/architecture-witness/v1/main-policy.digest");
/// The resolver's mechanism identifier, as the format page registers it.
const MECHANISM: &str = "keep.import-direction.resolver";
/// The version of the resolver's rules. Raise it when a rule changes what
/// the resolver reports without changing any other policy input.
const RULE_VERSION: u32 = 1;

fn resolver_policy() -> Result<ArchitecturePolicy, Box<dyn Error>> {
    let mut exceptions = BTreeSet::new();
    for entry in ARCHITECTURAL_EXCEPTIONS {
        exceptions.insert(ExceptionEntry::new(
            entry.scope.file,
            entry.scope.name,
            entry.owner,
            entry.retirement_issue,
            entry.approving_adr,
        )?);
    }
    Ok(ArchitecturePolicy::new(PolicyParts {
        mechanism: MECHANISM,
        rule_version: RULE_VERSION,
        source_prefix: CRATE_SOURCE_PREFIX,
        crate_root_file: CRATE_ROOT_FILE,
        adapter_module: ADAPTER_MODULE,
        governed_modules: &GOVERNED_MODULES,
        exceptions,
        exception_ceiling: u32::try_from(EXCEPTION_CEILING)?,
        bounds: ResolverBounds {
            source_bytes: SOURCE_BYTE_LIMIT,
            module_loads: u64::try_from(MODULE_LOAD_BUDGET)?,
            resolution_depth: u64::try_from(RESOLUTION_DEPTH_LIMIT)?,
            resolution_lookups: u64::try_from(RESOLUTION_LOOKUP_BUDGET)?,
            expanded_segments: u64::try_from(EXPANDED_SEGMENT_LIMIT)?,
        },
    })?)
}

#[test]
fn the_policy_the_resolver_runs_with_has_the_committed_digest() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        resolver_policy()?.digest().as_hex(),
        COMMITTED_DIGEST.trim_end_matches('\n')
    );
    Ok(())
}
