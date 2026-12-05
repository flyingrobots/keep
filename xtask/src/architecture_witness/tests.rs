//! This module owns the fixtures and typed values the witness laws share.
//!
//! The committed fixtures were assembled by hand, independently of the
//! encoder; `conformance/architecture-witness/v1/ORIGIN.md` says how. The
//! typed values here are written out field by field and never decoded from
//! a fixture, so a golden law compares two independent statements.

mod canonical_json_refusals;
mod construction;
mod corruption;
mod golden;
mod mutation;
mod policy_digest;
mod schema_agreement;
mod stability;

use std::collections::BTreeSet;
use std::error::Error;

use super::{
    ArchitecturePolicy, ArchitectureWitness, CheckedCommit, ExceptionEntry, KnownLimitation,
    LimitationKind, PolicyParts, ResolverBounds, TreeState, Violation, WitnessFindings,
};

type Law = Result<(), Box<dyn Error>>;

const CLEAN: &[u8] =
    include_bytes!("../../../conformance/architecture-witness/v1/clean.witness.json");
const VIOLATION: &[u8] =
    include_bytes!("../../../conformance/architecture-witness/v1/violation.witness.json");
const EXCEPTION: &[u8] =
    include_bytes!("../../../conformance/architecture-witness/v1/exception.witness.json");
const ZOO_MANIFEST: &str = include_str!("../../../conformance/architecture-zoo/v1/manifest.tsv");
/// The commit every fixture names: `origin/main` when the record was defined.
const FIXTURE_COMMIT: &str = "99f8084eda4512cf0bcab6a95faffc339dd5cfe2";

/// The policy on `main`, written out by hand from the ruling's inputs.
const fn main_parts() -> PolicyParts<'static> {
    PolicyParts {
        mechanism: "keep.import-direction.resolver",
        rule_version: 1,
        source_prefix: "src/",
        adapter_module: "adapters",
        governed_modules: &["authenticated_read", "pipeline", "store"],
        exceptions: BTreeSet::new(),
        exception_ceiling: 0,
        bounds: ResolverBounds {
            source_bytes: 1 << 20,
            module_loads: 2_000,
            resolution_depth: 16,
            resolution_lookups: 1_000,
            expanded_segments: 4_096,
        },
    }
}

/// The one register entry the exception fixture's policy holds.
fn fixture_exception() -> Result<ExceptionEntry, Box<dyn Error>> {
    Ok(ExceptionEntry::new(
        "src/store/reference_port_tests.rs",
        "ReferenceStore",
        "#255",
    )?)
}

/// The main policy with one register entry and a ceiling of one.
fn exception_parts() -> Result<PolicyParts<'static>, Box<dyn Error>> {
    Ok(PolicyParts {
        exceptions: BTreeSet::from([fixture_exception()?]),
        exception_ceiling: 1,
        ..main_parts()
    })
}

/// The resolver's limitations as the zoo manifest records them: a violation
/// it cannot enforce, or a lawful program it falsely reports.
fn zoo_limitations() -> Result<BTreeSet<KnownLimitation>, Box<dyn Error>> {
    let mut limitations = BTreeSet::new();
    for row in ZOO_MANIFEST.lines().skip(2) {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [fixture, _, truth, _, _, _, resolver, ..] = fields.as_slice() else {
            return Err(format!("zoo manifest row has too few fields: {row}").into());
        };
        let kind = match (*truth, *resolver) {
            ("violation", "cannot-enforce") => LimitationKind::CannotEnforce,
            ("lawful", "falsely-reports") => LimitationKind::FalselyReports,
            _ => continue,
        };
        limitations.insert(KnownLimitation::new(
            "keep.architecture-zoo/v1",
            fixture,
            kind,
        )?);
    }
    Ok(limitations)
}

/// A resolver witness over the fixture commit with the zoo's limitations.
fn resolver_witness(
    tree: TreeState,
    parts: PolicyParts<'_>,
    violations: BTreeSet<Violation>,
    exceptions_used: BTreeSet<ExceptionEntry>,
) -> Result<ArchitectureWitness, Box<dyn Error>> {
    let policy = ArchitecturePolicy::new(parts)?;
    Ok(ArchitectureWitness::new(
        CheckedCommit::new(FIXTURE_COMMIT, tree)?,
        "0.0.0",
        policy.claim().clone(),
        WitnessFindings {
            violations,
            exceptions_used,
            known_limitations: zoo_limitations()?,
        },
    )?)
}

fn clean_witness() -> Result<ArchitectureWitness, Box<dyn Error>> {
    resolver_witness(
        TreeState::Clean,
        main_parts(),
        BTreeSet::new(),
        BTreeSet::new(),
    )
}

fn violation_witness() -> Result<ArchitectureWitness, Box<dyn Error>> {
    let violations = BTreeSet::from([
        Violation::new("src/store/na\u{ef}ve_index.rs", "SegmentHeader")?,
        Violation::new("src/pipeline/sink.rs", "*")?,
    ]);
    resolver_witness(
        TreeState::Modified,
        main_parts(),
        violations,
        BTreeSet::new(),
    )
}

fn exception_witness() -> Result<ArchitectureWitness, Box<dyn Error>> {
    resolver_witness(
        TreeState::Clean,
        exception_parts()?,
        BTreeSet::new(),
        BTreeSet::from([fixture_exception()?]),
    )
}
