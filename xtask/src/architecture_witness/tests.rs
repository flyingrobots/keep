//! This module owns the fixtures and typed values the witness laws share.
//!
//! The committed fixtures were assembled by hand, independently of the
//! encoder; `conformance/architecture-witness/v1/ORIGIN.md` says how. The
//! typed values here are written out field by field and never decoded from
//! a fixture, so a golden law compares two independent statements.

mod canonical_json_refusals;
mod construction;
mod control_escapes;
mod finding_corruption;
mod golden;
mod member_corruption;
mod mutation;
mod policy_digest;
mod policy_input_mutation;
mod register_agreement;
mod schema_agreement;
mod schema_constraints;
mod schema_fixtures;
mod stability;
mod text_alphabet;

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
const ESCAPED: &[u8] =
    include_bytes!("../../../conformance/architecture-witness/v1/escaped.witness.json");
const ZOO_MANIFEST: &str = include_str!("../../../conformance/architecture-zoo/v1/manifest.tsv");
/// The commit every fixture names: `origin/main` when the record was defined.
const FIXTURE_COMMIT: &str = "99f8084eda4512cf0bcab6a95faffc339dd5cfe2";

/// The policy on `main`, written out by hand from the ruling's inputs.
const fn main_parts() -> PolicyParts<'static> {
    PolicyParts {
        mechanism: "keep.import-direction.resolver",
        rule_version: 1,
        source_prefix: "src/",
        crate_root_file: "src/lib.rs",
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
            use_group_depth: 16,
            inline_module_depth: 16,
        },
    }
}

/// The one register entry the exception fixture's policy holds.
fn fixture_exception() -> Result<ExceptionEntry, Box<dyn Error>> {
    Ok(ExceptionEntry::new(
        "src/store/reference_port_tests.rs",
        "ReferenceStore",
        "flyingrobots",
        "flyingrobots/keep#255",
        "docs/adr/0004-hexagonal-boundary-architecture.md",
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

/// A witness over the fixture commit, held to the policy `parts` state.
fn witness(
    tree: TreeState,
    checker_version: &str,
    parts: PolicyParts<'_>,
    findings: WitnessFindings,
) -> Result<ArchitectureWitness, Box<dyn Error>> {
    Ok(ArchitectureWitness::new(
        CheckedCommit::new(FIXTURE_COMMIT, tree)?,
        checker_version,
        &ArchitecturePolicy::new(parts)?,
        findings,
    )?)
}

fn clean_witness() -> Result<ArchitectureWitness, Box<dyn Error>> {
    let findings = WitnessFindings {
        known_limitations: zoo_limitations()?,
        ..WitnessFindings::default()
    };
    witness(TreeState::Clean, "0.0.0", main_parts(), findings)
}

fn violation_witness() -> Result<ArchitectureWitness, Box<dyn Error>> {
    let findings = WitnessFindings {
        violations: BTreeSet::from([
            Violation::new("src/store/na\u{ef}ve_index.rs", "SegmentHeader")?,
            Violation::new("src/pipeline/sink.rs", "*")?,
        ]),
        known_limitations: zoo_limitations()?,
        ..WitnessFindings::default()
    };
    witness(TreeState::Modified, "0.0.0", main_parts(), findings)
}

fn exception_witness() -> Result<ArchitectureWitness, Box<dyn Error>> {
    let findings = WitnessFindings {
        exceptions_used: BTreeSet::from([fixture_exception()?]),
        known_limitations: zoo_limitations()?,
        ..WitnessFindings::default()
    };
    witness(TreeState::Clean, "0.0.0", exception_parts()?, findings)
}

/// The witness whose strings need escapes and whose two last names sort one
/// way as UTF-8 bytes and the other way as UTF-16 code units: U+FF5E is
/// `EF BD 9E` and `FF5E`, U+1F600 is `F0 9F 98 80` and `D83D DE00`. The
/// record's array order is by UTF-8 bytes, so U+FF5E comes first.
fn escaped_witness() -> Result<ArchitectureWitness, Box<dyn Error>> {
    let findings = WitnessFindings {
        violations: BTreeSet::from([
            Violation::new("src/store/order.rs", "\u{1f600}")?,
            Violation::new("src/store/order.rs", "\u{ff5e}")?,
            Violation::new("src/store/na\u{ef}ve.rs", "a\"b\\c")?,
        ]),
        ..WitnessFindings::default()
    };
    witness(
        TreeState::Clean,
        "0.0.0+\"local\"\\build",
        main_parts(),
        findings,
    )
}
