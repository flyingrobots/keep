//! This module owns the record of what the import-direction resolver does
//! with every fixture of the architecture zoo.
//!
//! Oracle: the corpus manifest and `resolver.tsv`, which were recorded from
//! this resolver and are now the fixed expectation; each fixture's truth is
//! stated by hand in the manifest and is not derived from the resolver.
//! Subject: `observed_adapter_imports`, the law without its exception list.
//! The resolver is frozen: a disagreement here means its behaviour changed,
//! and the record is corrected only in a change that says why.

use std::collections::BTreeSet;
use std::error::Error;

use crate::architecture_zoo::BLIND_SPOT_FIXTURES;
use crate::architecture_zoo::fixture_tree::Zoo;
use crate::architecture_zoo::manifest::ZooRow;
use crate::architecture_zoo::manifest_word::Outcome;
use crate::architecture_zoo::observation::{Observation, parse_record};

use super::import_direction::observed_adapter_imports;

/// What the resolver does with one fixture's assembled tree.
fn observe(zoo: &Zoo, fixture: &str) -> Result<Observation, Box<dyn Error>> {
    let observation = match observed_adapter_imports(&zoo.sources(fixture)?) {
        Ok(imports) if imports.is_empty() => Observation::Silent,
        Ok(imports) => Observation::Reports(
            imports
                .into_iter()
                .map(|import| (import.file, import.name))
                .collect(),
        ),
        Err(error) => Observation::Refuses {
            variant: variant_name(&format!("{error:?}")),
            message: error.to_string(),
        },
    };
    Ok(observation)
}

/// The variant a derived `Debug` rendering opens with.
fn variant_name(debug: &str) -> String {
    debug
        .chars()
        .take_while(|character| character.is_alphanumeric())
        .collect()
}

/// The line the record would hold for this observation, with the outcome
/// word in front; `recorded` is rendered the same way.
fn line(fixture: &str, outcome: &str, observation: &str, detail: &str) -> String {
    format!("{fixture}\t{outcome}\t{observation}\t{detail}")
}

/// The line the live resolver earns for `row`.
fn observed_line(row: &ZooRow, observation: &Observation) -> String {
    let outcome = observation
        .outcome(row.truth, &row.reached_from)
        .map_or_else(
            |unattributable| format!("{unattributable:?}"),
            |outcome| outcome.word().to_owned(),
        );
    let (kind, detail) = observation.record();
    line(&row.fixture, &outcome, kind, &detail)
}

/// One fixture as the record states it and as the resolver treats it.
struct RecordedFixture {
    row: ZooRow,
    recorded: String,
    observation: Observation,
}

fn recorded_and_observed() -> Result<Vec<RecordedFixture>, Box<dyn Error>> {
    let zoo = Zoo::committed();
    let record = parse_record(&zoo.text("resolver.tsv")?)?;
    let mut lines = Vec::new();
    for row in zoo.manifest()? {
        let (kind, detail) = record
            .get(&row.fixture)
            .map_or(("unrecorded", "-"), |(kind, detail)| (kind, detail));
        let recorded = line(&row.fixture, row.resolver.word(), kind, detail);
        let observation = observe(&zoo, &row.fixture)?;
        lines.push(RecordedFixture {
            row,
            recorded,
            observation,
        });
    }
    Ok(lines)
}

#[test]
fn the_resolver_does_with_every_fixture_what_the_record_says() -> Result<(), Box<dyn Error>> {
    let (recorded, observed): (Vec<String>, Vec<String>) = recorded_and_observed()?
        .into_iter()
        .map(|fixture| {
            let observed = observed_line(&fixture.row, &fixture.observation);
            (fixture.recorded, observed)
        })
        .filter(|(recorded, observed)| recorded != observed)
        .unzip();
    assert_eq!(
        recorded.join("\n"),
        observed.join("\n"),
        "left: recorded lines that disagree; right: what the resolver does"
    );
    Ok(())
}

#[test]
fn the_record_holds_no_fixture_the_manifest_lacks() -> Result<(), Box<dyn Error>> {
    let zoo = Zoo::committed();
    let recorded: BTreeSet<String> = parse_record(&zoo.text("resolver.tsv")?)?
        .into_keys()
        .collect();
    let rows: BTreeSet<String> = zoo.manifest()?.into_iter().map(|row| row.fixture).collect();
    assert_eq!(recorded, rows);
    Ok(())
}

/// Calibration: the comparison above can fail for every row. Each row's
/// recorded outcome is replaced by each other outcome word in turn, and the
/// count of replacements that still agree with the resolver must be zero.
#[test]
fn changing_any_one_recorded_outcome_disagrees_with_the_resolver() -> Result<(), Box<dyn Error>> {
    let mut surviving = Vec::new();
    for RecordedFixture {
        row, observation, ..
    } in recorded_and_observed()?
    {
        let resolver = row.resolver;
        let observed = observation.outcome(row.truth, &row.reached_from).ok();
        let others = Outcome::WORDS
            .into_iter()
            .filter(|(other, _)| *other != resolver);
        for (other, word) in others {
            if observed == Some(other) {
                surviving.push(format!("{} as {word}", row.fixture));
            }
        }
        assert_eq!(observed, Some(resolver), "{}", row.fixture);
    }
    assert_eq!(surviving, Vec::<String>::new());
    Ok(())
}

/// Independent of the manifest: the seven blind-spot fixtures are run and
/// must pass with nothing reported and nothing refused.
#[test]
fn every_documented_blind_spot_fixture_passes_the_resolver_in_silence() -> Result<(), Box<dyn Error>>
{
    let zoo = Zoo::committed();
    let mut observed = Vec::new();
    for fixture in BLIND_SPOT_FIXTURES {
        observed.push((fixture, observe(&zoo, fixture)?));
    }
    let silent: Vec<(&str, Observation)> = BLIND_SPOT_FIXTURES
        .into_iter()
        .map(|fixture| (fixture, Observation::Silent))
        .collect();
    assert_eq!(observed, silent);
    Ok(())
}
