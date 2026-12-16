//! This module owns the laws that block-commented source is not evidence.

use super::{LAWS, NESTED_ROW, Tree, violation};
use crate::golden_file_worldline::GoldenError;

const ROOT_ROW: &str = "keep.example.required/v1\ttests/example_laws.rs\tan_existing_law\n";
const UNREGISTERED: &str = "keep.example.required/v1: tests/example/nested_laws.rs is not a module of test crate tests/example.rs, so an_existing_law is never compiled";

fn nested_tree(label: &str, suite: &str) -> Result<Tree, GoldenError> {
    let tree = Tree::new(label, NESTED_ROW)?;
    tree.write("tests/example/nested_laws.rs", LAWS)?;
    tree.write(
        "tests/example.rs",
        "#[path = \"example/suite.rs\"]\nmod suite;\n",
    )?;
    tree.write("tests/example/suite.rs", suite)?;
    Ok(tree)
}

#[test]
fn a_law_whose_module_declaration_is_block_commented_is_refused() -> Result<(), GoldenError> {
    let tree = nested_tree(
        "evidence-block-commented-module",
        "/*\n#[path = \"nested_laws.rs\"]\nmod nested_laws;\n*/\nmod other;\n",
    )?;
    assert_eq!(violation(tree.check()), Some(String::from(UNREGISTERED)));
    Ok(())
}

#[test]
fn a_module_declaration_inside_a_nested_block_comment_is_refused() -> Result<(), GoldenError> {
    let tree = nested_tree(
        "evidence-nested-block-comment",
        "/* outer /* inner */ still commented\nmod nested_laws;\n*/\nmod other;\n",
    )?;
    assert_eq!(violation(tree.check()), Some(String::from(UNREGISTERED)));
    Ok(())
}

#[test]
fn a_block_commented_declaration_after_a_raw_string_is_refused() -> Result<(), GoldenError> {
    let tree = nested_tree(
        "evidence-raw-string-then-comment",
        "const PATH: &str = r#\"C:\\ \"quoted\"#;\n/*\nmod nested_laws;\n*/\nmod other;\n",
    )?;
    assert_eq!(violation(tree.check()), Some(String::from(UNREGISTERED)));
    Ok(())
}

#[test]
fn a_declaration_after_a_closed_block_comment_is_admitted() -> Result<(), GoldenError> {
    let tree = nested_tree(
        "evidence-after-block-comment",
        "/* registers the laws */ mod nested_laws;\n",
    )?;
    assert!(
        tree.check().is_ok(),
        "code after a closed block comment must still register"
    );
    Ok(())
}

#[test]
fn a_block_commented_test_is_not_evidence() -> Result<(), GoldenError> {
    let tree = Tree::new("evidence-block-commented-test", ROOT_ROW)?;
    tree.write(
        "tests/example_laws.rs",
        "//! Example laws.\n\n/*\n#[test]\nfn an_existing_law() {}\n*/\n",
    )?;
    assert_eq!(
        violation(tree.check()),
        Some(String::from(
            "keep.example.required/v1: tests/example_laws.rs defines no #[test] fn an_existing_law"
        ))
    );
    Ok(())
}

const NO_LAW: &str =
    "keep.example.required/v1: tests/example_laws.rs defines no #[test] fn an_existing_law";

#[test]
fn a_test_inside_a_raw_string_fixture_is_not_evidence() -> Result<(), GoldenError> {
    let tree = Tree::new("evidence-test-in-raw-string", ROOT_ROW)?;
    tree.write(
        "tests/example_laws.rs",
        "//! Example laws.\n\nconst FIXTURE: &str = r#\"\n#[test]\nfn an_existing_law() {}\n\"#;\n",
    )?;
    assert_eq!(violation(tree.check()), Some(String::from(NO_LAW)));
    Ok(())
}

#[test]
fn a_test_inside_an_ordinary_string_fixture_is_not_evidence() -> Result<(), GoldenError> {
    let tree = Tree::new("evidence-test-in-string", ROOT_ROW)?;
    tree.write(
        "tests/example_laws.rs",
        "//! Example laws.\n\nconst FIXTURE: &str = \"\n#[test]\nfn an_existing_law() {}\n\";\n",
    )?;
    assert_eq!(violation(tree.check()), Some(String::from(NO_LAW)));
    Ok(())
}

#[test]
fn a_module_declaration_inside_a_string_fixture_is_refused() -> Result<(), GoldenError> {
    let tree = nested_tree(
        "evidence-module-in-string",
        "const FIXTURE: &str = \"\n#[path = \\\"nested_laws.rs\\\"]\nmod nested_laws;\n\";\nmod other;\n",
    )?;
    assert_eq!(violation(tree.check()), Some(String::from(UNREGISTERED)));
    Ok(())
}

#[test]
fn a_path_attribute_after_a_closed_block_comment_still_registers() -> Result<(), GoldenError> {
    let tree = nested_tree(
        "evidence-path-after-block-comment",
        "/* nested laws */ #[path = \"nested_laws.rs\"]\nmod nested_laws;\n",
    )?;
    assert!(
        tree.check().is_ok(),
        "a #[path] value must be read from the source, not the blanked view"
    );
    Ok(())
}
