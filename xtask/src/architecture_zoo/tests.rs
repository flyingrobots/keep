//! This module owns the laws of the zoo corpus that hold for any mechanism.
//!
//! Oracles: the fixture directories on disk; the ruling of 2026-12-05 for
//! the ten required categories;
//! `source_structure/rationale.md` and the record for #255 for the
//! documented blind spots, whose fixtures are named here by hand.

use std::collections::BTreeSet;
use std::error::Error;

use super::carried_fixture::CARRIED_FIXTURES;
use super::fixture_tree::Zoo;
use super::manifest_word::{Category, Outcome, Truth};
use super::module_reach::{named_from_root, unescaped};
use super::{BLIND_SPOT_FIXTURES, GOVERNED_BASE_MODULES, is_file_of_module};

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

/// A governed module with no violation of its own could be dropped from a
/// mechanism's governed list without any row changing.
#[test]
fn every_governed_module_of_the_base_has_a_violation_reached_only_from_it()
-> Result<(), Box<dyn Error>> {
    let rows = Zoo::committed().manifest()?;
    let has_violation = |module: &str| {
        rows.iter().any(|row| {
            row.truth == Truth::Violation
                && row
                    .reached_from
                    .iter()
                    .all(|file| is_file_of_module(file, module))
        })
    };
    let without: Vec<&str> = GOVERNED_BASE_MODULES
        .into_iter()
        .filter(|module| !has_violation(module))
        .collect();
    assert_eq!(without, Vec::<&str>::new());
    Ok(())
}

#[test]
fn every_fixture_carried_from_the_resolvers_tests_is_still_in_the_manifest()
-> Result<(), Box<dyn Error>> {
    let rows = Zoo::committed().manifest()?;
    let missing: Vec<&str> = CARRIED_FIXTURES
        .into_iter()
        .filter(|carried| !rows.iter().any(|row| row.fixture == *carried))
        .collect();
    assert_eq!(missing, Vec::<&str>::new());
    Ok(())
}

/// A violation written in a file nothing names is not in the tree, and a
/// mechanism that passes it has missed nothing.
#[test]
fn every_file_a_violation_is_reached_from_is_named_from_the_crate_root()
-> Result<(), Box<dyn Error>> {
    let zoo = Zoo::committed();
    let mut orphaned = Vec::new();
    for row in zoo.manifest()? {
        let named = named_from_root(&zoo.sources(&row.fixture)?);
        let unnamed = row.reached_from.difference(&named);
        orphaned.extend(unnamed.map(|file| format!("{}: {file}", row.fixture)));
    }
    assert_eq!(orphaned, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_file_is_named_by_a_mod_item_a_path_value_or_an_include_argument_and_not_otherwise() {
    let tree = [
        ("src/lib.rs", "mod store;\n"),
        (
            "src/store.rs",
            "mod child;\n#[path = \"\\x66oo\\u{2e}rs\"]\nmod escaped;\n",
        ),
        ("src/store/child.rs", "include!(\"spliced.rs\");\n"),
        ("src/store/inner/mod.rs", ""),
        ("src/foo.rs", ""),
        ("src/spliced.rs", ""),
        ("src/orphan.rs", "mod store;\n"),
    ];
    let sources = tree
        .iter()
        .map(|(file, text)| ((*file).to_owned(), (*text).to_owned()))
        .collect();
    let named: Vec<String> = named_from_root(&sources).into_iter().collect();
    assert_eq!(
        named,
        [
            "src/foo.rs",
            "src/lib.rs",
            "src/spliced.rs",
            "src/store.rs",
            "src/store/child.rs"
        ]
    );
}

#[test]
fn only_hexadecimal_byte_and_scalar_escapes_are_decoded() {
    assert_eq!(
        unescaped("\\x66oo\\u{2e}rs \\n \\xzz \\u{110000} \\"),
        "foo.rs \\n \\xzz \\u{110000} \\"
    );
}
