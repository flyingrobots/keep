//! This module owns the laws of the zoo manifest format.
//!
//! Oracle: the corpus README, which defines the version line, the ten
//! columns, the vocabularies and which outcome applies to which truth. Each
//! refusal is asserted by its exact variant.

use std::collections::BTreeSet;

use super::manifest::{ManifestError, ManifestRefusal, ZooRow, parse};
use super::manifest_word::{Category, Outcome, Truth};

const HEADING: &str = "keep.architecture-zoo/v1\n\
    fixture\tcategory\ttruth\treached_from\tadapter_item\tfiles\t\
    resolver\tname_set\tcrate_boundary\tstatement\n";

fn refusal(rows: &str) -> Option<ManifestError> {
    parse(&format!("{HEADING}{rows}")).err()
}

fn set(entries: &[&str]) -> BTreeSet<String> {
    entries.iter().map(|entry| (*entry).to_owned()).collect()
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
