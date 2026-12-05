//! This module owns declared-set admission laws.

use super::{DeclaredSet, DeclaredTest};
use crate::resource_profile::ResourceProfileError;
use crate::resource_profile::profile_limits::ResourceClass;

const SCOPE: &str = "policy::";
const DECLARATION: &str = "tools/declared_policy_tests.rs";

fn declared(names: &[&str]) -> Result<DeclaredSet, ResourceProfileError> {
    DeclaredSet::new(
        DECLARATION,
        names
            .iter()
            .map(|name| DeclaredTest::new((*name).to_owned(), ResourceClass::Small))
            .collect(),
    )
}

fn listed(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn an_empty_declared_set_is_refused() {
    assert!(matches!(
        declared(&[]),
        Err(ResourceProfileError::EmptyDeclaredSet)
    ));
}

#[test]
fn a_test_declared_twice_is_refused_by_name() {
    assert!(matches!(
        declared(&["policy::first", "policy::first"]),
        Err(ResourceProfileError::DuplicateDeclaration { test }) if test == "policy::first"
    ));
}

#[test]
fn a_declared_set_matching_its_scope_is_admitted() -> Result<(), ResourceProfileError> {
    let set = declared(&["policy::first", "policy::second"])?;

    set.reconcile(
        &listed(&["other::unrelated", "policy::second", "policy::first"]),
        SCOPE,
    )
}

#[test]
fn a_scoped_test_missing_from_the_declaration_is_refused() -> Result<(), ResourceProfileError> {
    let set = declared(&["policy::first"])?;

    let result = set.reconcile(
        &listed(&["policy::zulu", "policy::first", "policy::added"]),
        SCOPE,
    );

    assert!(matches!(
        result,
        Err(ResourceProfileError::DeclaredSetDrift { declaration: DECLARATION, missing, undeclared })
            if missing.is_empty() && undeclared == ["policy::added", "policy::zulu"]
    ));
    Ok(())
}

#[test]
fn a_declared_test_the_executable_lacks_is_refused() -> Result<(), ResourceProfileError> {
    let set = declared(&["policy::first", "policy::renamed"])?;

    let result = set.reconcile(&listed(&["policy::first"]), SCOPE);

    assert!(matches!(
        result,
        Err(ResourceProfileError::DeclaredSetDrift { declaration: DECLARATION, missing, undeclared })
            if missing == ["policy::renamed"] && undeclared.is_empty()
    ));
    Ok(())
}

#[test]
fn drift_names_the_file_to_edit_the_class_rule_and_every_test() {
    let error = ResourceProfileError::DeclaredSetDrift {
        declaration: DECLARATION,
        missing: vec![String::from("policy::renamed")],
        undeclared: vec![String::from("policy::added")],
    };

    assert_eq!(
        error.to_string(),
        "the declared test set disagrees with the test executable; edit \
         tools/declared_policy_tests.rs so it names each test once, as small when the test \
         only computes in memory and as medium when it touches the filesystem, a child \
         process or the repository\n  undeclared: policy::added\n  declared but absent: \
         policy::renamed"
    );
}
