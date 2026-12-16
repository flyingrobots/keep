//! Policy input laws: every input of the policy moves the digest.
//!
//! The policy and its bounds are destructured without a rest pattern, so a
//! new input does not compile until it is given a mutation here.

use std::collections::BTreeSet;

use super::super::{ArchitecturePolicy, ExceptionEntry, PolicyParts, ResolverBounds, WitnessError};
use super::{Law, main_parts};

type Mutations = Vec<(&'static str, PolicyParts<'static>)>;

/// One changed copy of the base policy for each input that is not a bound,
/// a governed module or a register entry.
///
/// The base is destructured without `..`, so a new policy input does not
/// compile until it is given a mutation.
fn rule_mutations() -> Mutations {
    let PolicyParts {
        mechanism: _,
        rule_version,
        source_prefix: _,
        crate_root_file: _,
        adapter_module: _,
        governed_modules: _,
        exceptions: _,
        exception_ceiling,
        bounds: _,
    } = main_parts();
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
            "crate root file",
            PolicyParts {
                crate_root_file: "src/main.rs",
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
    ]
}

/// One changed copy of the base policy for each way the governed modules
/// can change: one added, one removed, one renamed.
fn governed_mutations() -> Mutations {
    let governed = |modules| PolicyParts {
        governed_modules: modules,
        ..main_parts()
    };
    vec![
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

fn register_mutations() -> Result<Mutations, WitnessError> {
    const FILE: &str = "src/store/index.rs";
    const ISSUE: &str = "flyingrobots/keep#1";
    const RECORD: &str = "docs/adr/0004-hexagonal-boundary-architecture.md";
    let with_entry = |entry: Result<ExceptionEntry, WitnessError>| {
        Ok::<_, WitnessError>(PolicyParts {
            exceptions: BTreeSet::from([entry?]),
            exception_ceiling: 1,
            ..main_parts()
        })
    };
    let entry = ExceptionEntry::new;
    Ok(vec![
        (
            "exception added",
            with_entry(entry(FILE, "Catalog", "flyingrobots", ISSUE, RECORD))?,
        ),
        (
            "exception file",
            with_entry(entry(
                "src/store/catalog.rs",
                "Catalog",
                "flyingrobots",
                ISSUE,
                RECORD,
            ))?,
        ),
        (
            "exception name",
            with_entry(entry(FILE, "Segment", "flyingrobots", ISSUE, RECORD))?,
        ),
        (
            "exception owner",
            with_entry(entry(FILE, "Catalog", "git-stunts", ISSUE, RECORD))?,
        ),
        (
            "exception retirement issue",
            with_entry(entry(
                FILE,
                "Catalog",
                "flyingrobots",
                "flyingrobots/keep#2",
                RECORD,
            ))?,
        ),
        (
            "exception decision record",
            with_entry(entry(
                FILE,
                "Catalog",
                "flyingrobots",
                ISSUE,
                "docs/adr/0003-deterministic-content-defined-chunking-profiles.md",
            ))?,
        ),
    ])
}

/// Each bound raised by one.
///
/// The bounds are destructured without `..`, so a new bound does not compile
/// until it is named here and given a mutation.
fn bound_mutations() -> Mutations {
    let bounds = main_parts().bounds;
    let ResolverBounds {
        source_bytes: _,
        module_loads: _,
        resolution_depth: _,
        resolution_lookups: _,
        expanded_segments: _,
        use_group_depth: _,
        inline_module_depth: _,
    } = bounds;
    let raised = |input, bound: fn(&mut ResolverBounds) -> &mut u64| {
        let mut changed = bounds;
        let field = bound(&mut changed);
        *field = field.saturating_add(1);
        (
            input,
            PolicyParts {
                bounds: changed,
                ..main_parts()
            },
        )
    };
    vec![
        raised("source byte bound", |changed| &mut changed.source_bytes),
        raised("module load bound", |changed| &mut changed.module_loads),
        raised("resolution depth bound", |changed| {
            &mut changed.resolution_depth
        }),
        raised("resolution lookup bound", |changed| {
            &mut changed.resolution_lookups
        }),
        raised("expanded segment bound", |changed| {
            &mut changed.expanded_segments
        }),
        raised("use-tree group depth bound", |changed| {
            &mut changed.use_group_depth
        }),
        raised("inline module depth bound", |changed| {
            &mut changed.inline_module_depth
        }),
    ]
}

#[test]
fn changing_any_one_policy_input_changes_the_digest() -> Law {
    let base = ArchitecturePolicy::new(main_parts())?;
    let mut digests = BTreeSet::from([base.digest().clone()]);
    let mut mutations = rule_mutations();
    mutations.extend(governed_mutations());
    mutations.extend(register_mutations()?);
    mutations.extend(bound_mutations());
    for (input, parts) in mutations {
        let changed = ArchitecturePolicy::new(parts)?;
        assert!(
            digests.insert(changed.digest().clone()),
            "changing the {input} left the digest equal to another policy's"
        );
    }
    assert_eq!(digests.len(), 23, "22 single-input mutations and the base");
    Ok(())
}
