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

use crate::architecture_zoo::fixture_tree::Zoo;
use crate::architecture_zoo::manifest::ZooRow;
use crate::architecture_zoo::manifest_word::Outcome;
use crate::architecture_zoo::observation::{Observation, parse_record};
use crate::architecture_zoo::{BLIND_SPOT_FIXTURES, GOVERNED_BASE_MODULES, is_file_of_module};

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

/// One fixture as the record states it and as the resolver treats it.
struct RecordedFixture {
    row: ZooRow,
    /// The `observation` and `detail` fields of the fixture's record line.
    recorded: (String, String),
    observation: Observation,
}

impl RecordedFixture {
    /// The recorded line and the line the resolver earns, when they differ.
    /// A line is the outcome word, then the observation and its detail.
    fn disagreement(&self) -> Option<(String, String)> {
        let line = |outcome: &str, observation: &str, detail: &str| {
            format!("{}\t{outcome}\t{observation}\t{detail}", self.row.fixture)
        };
        let (kind, detail) = &self.recorded;
        let recorded = line(self.row.resolver.word(), kind, detail);
        let outcome = self
            .observation
            .outcome(self.row.truth, &self.row.reached_from)
            .map_or_else(
                |unattributable| format!("{unattributable:?}"),
                |outcome| outcome.word().to_owned(),
            );
        let (kind, detail) = self.observation.record();
        let observed = line(&outcome, kind, &detail);
        (recorded != observed).then_some((recorded, observed))
    }

    /// The same fixture with another outcome word in the manifest.
    fn with_outcome(&self, resolver: Outcome) -> Self {
        Self {
            row: ZooRow {
                resolver,
                ..self.row.clone()
            },
            recorded: self.recorded.clone(),
            observation: self.observation.clone(),
        }
    }

    /// The same fixture with other fields in its record line.
    fn with_record(&self, observation: &str, detail: &str) -> Self {
        Self {
            row: self.row.clone(),
            recorded: (observation.to_owned(), detail.to_owned()),
            observation: self.observation.clone(),
        }
    }
}

/// Every manifest row with its record line and the live observation.
fn recorded_fixtures() -> Result<Vec<RecordedFixture>, Box<dyn Error>> {
    let zoo = Zoo::committed();
    let record = parse_record(&zoo.text("resolver.tsv")?)?;
    let unrecorded = ("unrecorded".to_owned(), "-".to_owned());
    let mut fixtures = Vec::new();
    for row in zoo.manifest()? {
        fixtures.push(RecordedFixture {
            recorded: record.get(&row.fixture).unwrap_or(&unrecorded).clone(),
            observation: observe(&zoo, &row.fixture)?,
            row,
        });
    }
    Ok(fixtures)
}

#[test]
fn the_resolver_does_with_every_fixture_what_the_record_says() -> Result<(), Box<dyn Error>> {
    let (recorded, observed): (Vec<String>, Vec<String>) = recorded_fixtures()?
        .iter()
        .filter_map(RecordedFixture::disagreement)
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

/// Mutation: the comparison of the first law is run again on a changed
/// record. For every fixture, each other outcome word in the manifest, a
/// different observation kind and a lengthened detail must each disagree
/// with the resolver; a change that still agrees is listed.
#[test]
fn every_single_change_to_a_fixtures_record_disagrees_with_the_resolver()
-> Result<(), Box<dyn Error>> {
    let mut surviving = Vec::new();
    for fixture in recorded_fixtures()? {
        let (kind, detail) = &fixture.recorded;
        let other_words = Outcome::WORDS
            .into_iter()
            .filter(|(other, _)| *other != fixture.row.resolver)
            .map(|(other, word)| (word, fixture.with_outcome(other)));
        let other_records = [
            ("kind", fixture.with_record("unrecorded", detail)),
            (
                "detail",
                fixture.with_record(kind, &format!("{detail} more")),
            ),
        ];
        for (change, changed) in other_words.chain(other_records) {
            if changed.disagreement().is_none() {
                surviving.push(format!("{} as {change}", fixture.row.fixture));
            }
        }
    }
    assert_eq!(surviving, Vec::<String>::new());
    Ok(())
}

/// Independent of the manifest: the documented blind-spot fixtures are run and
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

/// The resolver governs a fixed list. If a base module left that list, the
/// violations reached only from it would pass in silence, and this law
/// names the module.
#[test]
fn the_resolver_detects_a_violation_reached_only_from_each_governed_base_module()
-> Result<(), Box<dyn Error>> {
    let fixtures = recorded_fixtures()?;
    let detected_in = |module: &str| {
        fixtures.iter().any(|fixture| {
            let reached = &fixture.row.reached_from;
            let outcome = fixture.observation.outcome(fixture.row.truth, reached);
            outcome == Ok(Outcome::Detects)
                && reached.iter().all(|file| is_file_of_module(file, module))
        })
    };
    let undetected: Vec<&str> = GOVERNED_BASE_MODULES
        .into_iter()
        .filter(|module| !detected_in(module))
        .collect();
    assert_eq!(undetected, Vec::<&str>::new());
    Ok(())
}
