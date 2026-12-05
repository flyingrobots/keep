//! This module owns the laws of the zoo corpus that hold for any mechanism.
//!
//! Oracles: the corpus README for the manifest format and the outcome
//! definitions; the ruling of 2026-12-05 for the ten required categories;
//! `source_structure/rationale.md` and the record for #255 for the seven
//! blind spots, whose fixtures are named here by hand.

use std::collections::BTreeSet;
use std::error::Error;

use super::BLIND_SPOT_FIXTURES;
use super::fixture_tree::Zoo;
use super::manifest::{ManifestError, ManifestRefusal, ZooRow, parse};
use super::manifest_word::{Category, Outcome, Truth};
use super::observation::{Observation, Unattributable};

const HEADING: &str = "keep.architecture-zoo/v1\n\
    fixture\tcategory\ttruth\treached_from\tadapter_item\tfiles\t\
    resolver\tname_set\tcrate_boundary\tstatement\n";

fn refusal(rows: &str) -> Option<ManifestError> {
    parse(&format!("{HEADING}{rows}")).err()
}

fn set(entries: &[&str]) -> BTreeSet<String> {
    entries.iter().map(|entry| (*entry).to_owned()).collect()
}

fn reports(pairs: &[(&str, &str)]) -> Observation {
    Observation::Reports(
        pairs
            .iter()
            .map(|(file, name)| ((*file).to_owned(), (*name).to_owned()))
            .collect(),
    )
}

#[test]
fn every_category_the_ruling_requires_has_at_least_one_fixture() -> Result<(), Box<dyn Error>> {
    let rows = Zoo::committed().manifest()?;
    let empty: Vec<Category> = Category::REQUIRED
        .into_iter()
        .filter(|required| !rows.iter().any(|row| row.category == *required))
        .collect();
    assert_eq!(empty, Vec::new());
    Ok(())
}

#[test]
fn every_required_category_holds_a_violation_and_not_only_lawful_controls()
-> Result<(), Box<dyn Error>> {
    let rows = Zoo::committed().manifest()?;
    let violates = |required: &Category| {
        rows.iter()
            .any(|row| row.category == *required && row.truth == Truth::Violation)
    };
    let without: Vec<Category> = Category::REQUIRED
        .into_iter()
        .filter(|required| !violates(required))
        .collect();
    assert_eq!(without, Vec::new());
    Ok(())
}

#[test]
fn the_manifest_rows_and_the_fixture_directories_are_the_same_set() -> Result<(), Box<dyn Error>> {
    let zoo = Zoo::committed();
    let rows: BTreeSet<String> = zoo.manifest()?.into_iter().map(|row| row.fixture).collect();
    assert_eq!(rows, zoo.fixtures()?);
    Ok(())
}

#[test]
fn every_row_lists_exactly_the_files_its_fixture_directory_holds() -> Result<(), Box<dyn Error>> {
    let zoo = Zoo::committed();
    for row in zoo.manifest()? {
        let held: BTreeSet<String> = zoo.overlay(&row.fixture)?.into_keys().collect();
        assert_eq!(row.files, held, "{}", row.fixture);
    }
    Ok(())
}

/// The resolver governs a fixed list that is about to lose `reference`, so
/// a fixture that reached from there would change outcome for a reason that
/// is not its construct.
#[test]
fn no_fixture_reaches_an_adapter_item_from_the_reference_module() -> Result<(), Box<dyn Error>> {
    let from_reference: Vec<String> = Zoo::committed()
        .manifest()?
        .into_iter()
        .flat_map(|row| row.reached_from)
        .filter(|file| file.starts_with("src/reference"))
        .collect();
    assert_eq!(from_reference, Vec::<String>::new());
    Ok(())
}

#[test]
fn each_documented_blind_spot_is_a_violation_recorded_as_unenforced_by_the_resolver()
-> Result<(), Box<dyn Error>> {
    let rows = Zoo::committed().manifest()?;
    let recorded = |fixture: &str| {
        rows.iter()
            .find(|row| row.fixture == fixture)
            .map(|row| (row.truth, row.resolver))
    };
    let otherwise: Vec<&str> = BLIND_SPOT_FIXTURES
        .into_iter()
        .filter(|fixture| recorded(fixture) != Some((Truth::Violation, Outcome::CannotEnforce)))
        .collect();
    assert_eq!(otherwise, Vec::<&str>::new());
    Ok(())
}

#[test]
fn the_mechanisms_that_have_not_run_are_recorded_as_not_yet_run() -> Result<(), Box<dyn Error>> {
    let ran: Vec<String> = Zoo::committed()
        .manifest()?
        .into_iter()
        .filter(|row| {
            (row.name_set, row.crate_boundary) != (Outcome::NotYetRun, Outcome::NotYetRun)
        })
        .map(|row| row.fixture)
        .collect();
    assert_eq!(ran, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_well_formed_row_is_admitted_with_its_lists_as_sets() {
    let line = "a\tglob-import\tviolation\tsrc/b.rs src/c.rs\tPolicy\tsrc/a.rs src/b.rs src/c.rs\t\
        detects\tcannot-enforce\tnot-yet-run\twords\n";
    assert_eq!(
        parse(&format!("{HEADING}{line}")),
        Ok(vec![ZooRow {
            fixture: "a".to_owned(),
            category: Category::GlobImport,
            truth: Truth::Violation,
            reached_from: set(&["src/b.rs", "src/c.rs"]),
            files: set(&["src/a.rs", "src/b.rs", "src/c.rs"]),
            resolver: Outcome::Detects,
            name_set: Outcome::CannotEnforce,
            crate_boundary: Outcome::NotYetRun,
        }])
    );
}

#[test]
fn an_outcome_word_the_format_does_not_define_is_refused() {
    let line = "a\tglob-import\tlawful\t-\t-\tsrc/a.rs\tpasses\tnot-yet-run\tnot-yet-run\twords\n";
    assert_eq!(
        refusal(line),
        Some(ManifestError {
            line: 3,
            refusal: ManifestRefusal::UnknownWord {
                column: "resolver",
                word: "passes".to_owned(),
            },
        })
    );
}

#[test]
fn an_outcome_that_means_nothing_for_the_rows_truth_is_refused() {
    let line =
        "a\tglob-import\tlawful\t-\t-\tsrc/a.rs\tnot-yet-run\tcannot-enforce\tnot-yet-run\tw\n";
    assert_eq!(
        refusal(line),
        Some(ManifestError {
            line: 3,
            refusal: ManifestRefusal::OutcomeInvalidForTruth {
                column: "name_set",
                outcome: Outcome::CannotEnforce,
                truth: Truth::Lawful,
            },
        })
    );
}

#[test]
fn a_violation_that_is_reached_from_nowhere_is_refused() {
    let line =
        "a\tglob-import\tviolation\t-\tPolicy\tsrc/a.rs\tdetects\tnot-yet-run\tnot-yet-run\tw\n";
    assert_eq!(
        refusal(line).map(|error| error.refusal),
        Some(ManifestRefusal::ReachedFromDisagreesWithTruth)
    );
}

#[test]
fn a_lawful_row_that_names_an_adapter_item_is_refused() {
    let line = "a\tglob-import\tlawful\t-\tPolicy\tsrc/a.rs\tadmits\tnot-yet-run\tnot-yet-run\tw\n";
    assert_eq!(
        refusal(line).map(|error| error.refusal),
        Some(ManifestRefusal::AdapterItemDisagreesWithTruth)
    );
}

#[test]
fn a_violation_reached_from_a_file_the_fixture_does_not_hold_is_refused() {
    let line = "a\tglob-import\tviolation\tsrc/b.rs\tPolicy\tsrc/a.rs\tdetects\tnot-yet-run\tnot-yet-run\tw\n";
    assert_eq!(
        refusal(line).map(|error| error.refusal),
        Some(ManifestRefusal::ReachedFromOutsideFiles)
    );
}

#[test]
fn a_second_row_for_one_fixture_is_refused_at_its_line() {
    let line = "a\tglob-import\tlawful\t-\t-\tsrc/a.rs\tadmits\tnot-yet-run\tnot-yet-run\twords\n";
    assert_eq!(
        refusal(&format!("{line}{line}")),
        Some(ManifestError {
            line: 4,
            refusal: ManifestRefusal::DuplicateFixture,
        })
    );
}

#[test]
fn a_row_with_a_missing_or_empty_field_is_refused() {
    let short = "a\tglob-import\tlawful\t-\t-\tsrc/a.rs\tadmits\tnot-yet-run\tnot-yet-run\n";
    let empty = "a\tglob-import\tlawful\t-\t-\tsrc/a.rs\tadmits\tnot-yet-run\tnot-yet-run\t\n";
    assert_eq!(
        (
            refusal(short).map(|error| error.refusal),
            refusal(empty).map(|error| error.refusal)
        ),
        (
            Some(ManifestRefusal::FieldCount { observed: 9 }),
            Some(ManifestRefusal::EmptyField {
                column: "statement"
            })
        )
    );
}

#[test]
fn a_file_list_out_of_order_or_repeated_is_refused() {
    let line =
        "a\tglob-import\tlawful\t-\t-\tsrc/b.rs src/a.rs\tadmits\tnot-yet-run\tnot-yet-run\tw\n";
    let twice =
        "a\tglob-import\tlawful\t-\t-\tsrc/a.rs src/a.rs\tadmits\tnot-yet-run\tnot-yet-run\tw\n";
    let unsorted = Some(ManifestRefusal::UnsortedList { column: "files" });
    assert_eq!(
        (
            refusal(line).map(|error| error.refusal),
            refusal(twice).map(|error| error.refusal)
        ),
        (
            Some(ManifestRefusal::UnsortedList { column: "files" }),
            unsorted
        )
    );
}

#[test]
fn a_manifest_of_another_version_or_without_one_final_line_feed_is_refused() {
    let other = parse("keep.architecture-zoo/v2\n").err();
    let unended = parse(HEADING.trim_end()).err();
    let padded = parse(&format!("{HEADING}\n")).err();
    assert_eq!(
        (
            other.map(|error| error.refusal),
            unended.map(|error| error.refusal),
            padded.map(|error| error.refusal)
        ),
        (
            Some(ManifestRefusal::Version {
                observed: "keep.architecture-zoo/v2".to_owned()
            }),
            Some(ManifestRefusal::FinalLineFeed),
            Some(ManifestRefusal::FinalLineFeed)
        )
    );
}

#[test]
fn silence_is_unenforced_for_a_violation_and_admission_for_a_lawful_fixture() {
    let reached = set(&["src/store.rs"]);
    assert_eq!(
        (
            Observation::Silent.outcome(Truth::Violation, &reached),
            Observation::Silent.outcome(Truth::Unclassifiable, &set(&[])),
            Observation::Silent.outcome(Truth::Lawful, &set(&[]))
        ),
        (
            Ok(Outcome::CannotEnforce),
            Ok(Outcome::CannotEnforce),
            Ok(Outcome::Admits)
        )
    );
}

#[test]
fn a_refusal_is_a_conservative_refusal_whatever_the_truth() {
    let refused = Observation::Refuses {
        variant: "IncludedSource".to_owned(),
        message: "words".to_owned(),
    };
    assert_eq!(
        (
            refused.outcome(Truth::Violation, &set(&["src/store.rs"])),
            refused.outcome(Truth::Unclassifiable, &set(&[])),
            refused.outcome(Truth::Lawful, &set(&[]))
        ),
        (
            Ok(Outcome::ConservativelyRefuses),
            Ok(Outcome::ConservativelyRefuses),
            Ok(Outcome::ConservativelyRefuses)
        )
    );
}

#[test]
fn a_report_is_detection_only_in_exactly_the_files_that_reach_the_item() {
    let both = set(&["src/store.rs", "src/store/child.rs"]);
    let parent_only = reports(&[("src/store.rs", "ReadError")]);
    let each = reports(&[
        ("src/store.rs", "ReadError"),
        ("src/store/child.rs", "ReadError"),
    ]);
    assert_eq!(
        (
            each.outcome(Truth::Violation, &both),
            parent_only.outcome(Truth::Violation, &both)
        ),
        (
            Ok(Outcome::Detects),
            Err(Unattributable {
                reached_from: both.clone(),
                reported_in: set(&["src/store.rs"]),
            })
        )
    );
}

#[test]
fn a_report_in_a_lawful_fixture_is_false_and_in_an_unreadable_one_has_no_cause() {
    let report = reports(&[("src/store.rs", "Policy")]);
    assert_eq!(
        (
            report.outcome(Truth::Lawful, &set(&[])),
            report.outcome(Truth::Unclassifiable, &set(&[]))
        ),
        (
            Ok(Outcome::FalselyReports),
            Err(Unattributable {
                reached_from: set(&[]),
                reported_in: set(&["src/store.rs"]),
            })
        )
    );
}

#[test]
fn an_observation_is_recorded_as_its_kind_and_its_evidence() {
    let refused = Observation::Refuses {
        variant: "IncludedSource".to_owned(),
        message: "words".to_owned(),
    };
    let report = reports(&[("src/store.rs", "policy"), ("src/store.rs", "*")]);
    assert_eq!(
        (
            Observation::Silent.record(),
            report.record(),
            refused.record()
        ),
        (
            ("silent", "-".to_owned()),
            ("reports", "src/store.rs:* src/store.rs:policy".to_owned()),
            ("refuses", "IncludedSource: words".to_owned())
        )
    );
}
