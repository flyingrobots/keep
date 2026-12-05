//! This module owns the laws of the zoo corpus that hold for any mechanism.
//!
//! Oracles: the fixture directories on disk; the ruling of 2026-12-05 for
//! the ten required categories;
//! `source_structure/rationale.md` and the record for #255 for the seven
//! blind spots, whose fixtures are named here by hand.

use std::collections::BTreeSet;
use std::error::Error;

use super::BLIND_SPOT_FIXTURES;
use super::fixture_tree::Zoo;
use super::manifest_word::{Category, Outcome, Truth};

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
