//! This module owns the laws that turn an observation into an outcome word.
//!
//! Oracle: the outcome table in the corpus README.

use std::collections::BTreeSet;

use super::manifest_word::{Outcome, Truth};
use super::observation::{Observation, Unattributable};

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
