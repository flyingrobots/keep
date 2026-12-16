//! This module owns the law that binds the committed policy digest to the
//! resolver's own constants and to the register the ratchet admits.
//!
//! The policy is built here from the constants the resolver runs with and
//! from an [`AdmittedRegister`], which only the exception ratchet can
//! produce. The law obtains it the way the production check does: it reads
//! the checkout's inventory, reads the numbered decision records through
//! `DecisionRecords::read`, and holds the committed register to the
//! production ceiling. A register the ratchet refuses therefore yields no
//! policy and no digest.
//!
//! No checked source is read into the policy. A change to any constant or
//! to the register moves the digest and fails this law until the golden
//! value, the preimage fixture and the format page are updated together.

use std::collections::BTreeSet;
use std::error::Error;
use std::path::Path;

use xtask::architecture_witness::{
    ArchitecturePolicy, ExceptionEntry, PolicyParts, ResolverBounds,
};

use super::super::crate_modules::MODULE_LOAD_BUDGET;
use super::super::module_source::INLINE_MODULE_DEPTH_LIMIT;
use super::super::name_resolution::{RESOLUTION_DEPTH_LIMIT, RESOLUTION_LOOKUP_BUDGET};
use super::super::use_tree::{EXPANDED_SEGMENT_LIMIT, GROUP_DEPTH_LIMIT};
use super::super::{
    ADAPTER_MODULE, CRATE_ROOT_FILE, CRATE_SOURCE_PREFIX, GOVERNED_MODULES, SOURCE_BYTE_LIMIT,
};
use crate::repository_file::RepositoryRoot;
use crate::source_structure::decision_record::DecisionRecords;
use crate::source_structure::exception_ratchet::{self, AdmittedRegister, EXCEPTION_CEILING};
use crate::source_structure::exception_register::ARCHITECTURAL_EXCEPTIONS;
use crate::source_structure::source_inventory;

/// Oracle: `b3sum` 1.8.5 over the hand-assembled preimage fixture.
pub(super) const COMMITTED_DIGEST: &str =
    include_str!("../../../../../conformance/architecture-witness/v1/main-policy.digest");
/// The resolver's mechanism identifier, as the format page registers it.
const MECHANISM: &str = "keep.import-direction.resolver";
/// The version of the resolver's rules. Raise it when a rule changes what
/// the resolver reports without changing any other policy input.
const RULE_VERSION: u32 = 1;

/// The checkout this test was built from.
pub(super) fn checkout() -> Result<&'static Path, Box<dyn Error>> {
    Ok(Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("the xtask manifest has no repository parent")?)
}

/// The decision records of the repository at `repository`, read as
/// `source_structure::check` reads them.
fn decision_records(repository: &Path) -> Result<DecisionRecords, Box<dyn Error>> {
    let source_root = RepositoryRoot::open(repository)?;
    let inventory = source_inventory::collect(&source_root.process_directory()?)?;
    Ok(DecisionRecords::read(
        &source_root,
        &inventory.executable_candidates,
    )?)
}

/// The policy the resolver runs with, over a register the ratchet admitted.
fn resolver_policy(register: AdmittedRegister<'_>) -> Result<ArchitecturePolicy, Box<dyn Error>> {
    let mut exceptions = BTreeSet::new();
    for entry in register.exceptions() {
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
            use_group_depth: u64::from(GROUP_DEPTH_LIMIT),
            inline_module_depth: u64::from(INLINE_MODULE_DEPTH_LIMIT),
        },
    })?)
}

/// The policy the resolver runs with in the repository at `repository`: its
/// constants, over the register the ratchet admits from that repository's
/// decision records.
pub(super) fn policy_of(repository: &Path) -> Result<ArchitecturePolicy, Box<dyn Error>> {
    let records = decision_records(repository)?;
    let register = exception_ratchet::hold(ARCHITECTURAL_EXCEPTIONS, EXCEPTION_CEILING, &records)?;
    resolver_policy(register)
}

#[test]
fn the_policy_the_resolver_runs_with_has_the_committed_digest() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        policy_of(checkout()?)?.digest().as_hex(),
        COMMITTED_DIGEST.trim_end_matches('\n')
    );
    Ok(())
}
