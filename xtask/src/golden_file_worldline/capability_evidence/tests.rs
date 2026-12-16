//! This module owns the capability-evidence admission laws.

use std::fs;
use std::path::Path;

use super::check;
use crate::golden_file_worldline::{Corpus, GoldenError};
use crate::test_directory::TestDirectory;

const CAPABILITIES: &str = "# keep.golden-file-worldline.capabilities/v1\n\
capability\tposture\tfirst_milestone\towning_issues\tclaim\n\
keep.example.required/v1\trequired\tM1\t1\tan evidenced claim\n\
keep.example.future/v1\tdeclared-future\tM2\t2\ta later claim\n";
const EVIDENCE_HEADER: &str = "# keep.golden-file-worldline.capability-evidence/v1\n\
capability\tlaw_file\tlaw\n";
const LAWS: &str = "//! Example laws.\n\n#[test]\nfn an_existing_law() {}\n\nfn not_a_law() {}\n";

struct Tree {
    directory: TestDirectory,
}

impl Tree {
    fn new(label: &str, evidence_rows: &str) -> Result<Self, GoldenError> {
        let directory = TestDirectory::create(label)
            .map_err(|source| GoldenError::io("create evidence tree", "temporary", source))?;
        let tree = Self { directory };
        tree.write("corpus/capabilities.tsv", CAPABILITIES)?;
        tree.write(
            "corpus/capability-evidence.tsv",
            &format!("{EVIDENCE_HEADER}{evidence_rows}"),
        )?;
        tree.write("tests/example_laws.rs", LAWS)?;
        Ok(tree)
    }

    fn write(&self, relative: &str, contents: &str) -> Result<(), GoldenError> {
        let path = self.directory.path().join(relative);
        let parent = path
            .parent()
            .ok_or_else(|| GoldenError::violation("evidence path has no parent"))?;
        fs::create_dir_all(parent)
            .map_err(|source| GoldenError::io("create evidence directory", parent, source))?;
        fs::write(&path, contents)
            .map_err(|source| GoldenError::io("write evidence file", &path, source))
    }

    fn check(&self) -> Result<(), GoldenError> {
        let root = self.directory.path().to_path_buf();
        check(&Corpus::open(root.join("corpus"))?, &Corpus::open(root)?)
    }
}

fn violation(result: Result<(), GoldenError>) -> Option<String> {
    match result {
        Err(GoldenError::Violation(message)) => Some(message),
        _ => None,
    }
}

#[test]
fn a_required_capability_naming_an_existing_law_is_admitted() -> Result<(), GoldenError> {
    let tree = Tree::new(
        "evidence-admitted",
        "keep.example.required/v1\ttests/example_laws.rs\tan_existing_law\n",
    )?;
    assert!(tree.check().is_ok(), "an existing #[test] law must admit");
    Ok(())
}

#[test]
fn a_required_capability_naming_an_absent_law_is_refused() -> Result<(), GoldenError> {
    let tree = Tree::new(
        "evidence-absent-law",
        "keep.example.required/v1\ttests/example_laws.rs\ta_deleted_law\n",
    )?;
    assert_eq!(
        violation(tree.check()),
        Some(String::from(
            "keep.example.required/v1: tests/example_laws.rs defines no #[test] fn a_deleted_law"
        ))
    );
    Ok(())
}

#[test]
fn a_function_without_a_test_attribute_is_not_evidence() -> Result<(), GoldenError> {
    let tree = Tree::new(
        "evidence-not-a-test",
        "keep.example.required/v1\ttests/example_laws.rs\tnot_a_law\n",
    )?;
    assert_eq!(
        violation(tree.check()),
        Some(String::from(
            "keep.example.required/v1: tests/example_laws.rs defines no #[test] fn not_a_law"
        ))
    );
    Ok(())
}

#[test]
fn evidence_for_a_capability_that_is_not_required_is_refused() -> Result<(), GoldenError> {
    let tree = Tree::new(
        "evidence-future",
        "keep.example.future/v1\ttests/example_laws.rs\tan_existing_law\n",
    )?;
    assert_eq!(
        violation(tree.check()),
        Some(String::from(
            "keep.example.future/v1: evidence names a capability that is not required"
        ))
    );
    Ok(())
}

#[test]
fn evidence_for_an_undeclared_capability_is_refused() -> Result<(), GoldenError> {
    let tree = Tree::new(
        "evidence-undeclared",
        "keep.example.unknown/v1\ttests/example_laws.rs\tan_existing_law\n",
    )?;
    assert_eq!(
        violation(tree.check()),
        Some(String::from(
            "keep.example.unknown/v1: evidence names a capability that is not required"
        ))
    );
    Ok(())
}

#[test]
fn a_duplicate_evidence_row_is_refused() -> Result<(), GoldenError> {
    let row = "keep.example.required/v1\ttests/example_laws.rs\tan_existing_law\n";
    let tree = Tree::new("evidence-duplicate", &format!("{row}{row}"))?;
    assert_eq!(
        violation(tree.check()),
        Some(String::from(
            "capability-evidence.tsv: duplicate row keep.example.required/v1 tests/example_laws.rs an_existing_law"
        ))
    );
    Ok(())
}

#[test]
fn a_law_file_outside_the_tests_tree_is_refused() -> Result<(), GoldenError> {
    let tree = Tree::new(
        "evidence-outside-tests",
        "keep.example.required/v1\tcorpus/capabilities.tsv\tan_existing_law\n",
    )?;
    assert_eq!(
        violation(tree.check()),
        Some(String::from(
            "keep.example.required/v1: law file corpus/capabilities.tsv is not a Rust file under tests/"
        ))
    );
    Ok(())
}

#[test]
fn a_law_name_that_is_not_a_rust_identifier_is_refused() -> Result<(), GoldenError> {
    let tree = Tree::new(
        "evidence-law-name",
        "keep.example.required/v1\ttests/example_laws.rs\tan_existing_law(\n",
    )?;
    assert_eq!(
        violation(tree.check()),
        Some(String::from(
            "keep.example.required/v1: law name \"an_existing_law(\" is not a snake_case identifier"
        ))
    );
    Ok(())
}

#[test]
fn the_repository_evidence_names_only_existing_laws() -> Result<(), GoldenError> {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or_else(|| GoldenError::violation("xtask has no parent directory"))?
        .to_path_buf();
    let corpus = Corpus::open(repository.join("conformance/golden-file-worldline/v1"))?;
    check(&corpus, &Corpus::open(repository)?)
}

#[test]
fn a_required_capability_without_evidence_rows_is_refused() -> Result<(), GoldenError> {
    let tree = Tree::new(
        "evidence-required-unevidenced",
        "keep.example.required/v1\ttests/example_laws.rs\tan_existing_law\n",
    )?;
    tree.write(
        "corpus/capabilities.tsv",
        &format!("{CAPABILITIES}keep.example.unevidenced/v1\trequired\tM1\t3\tan unproved claim\n"),
    )?;
    assert_eq!(
        violation(tree.check()),
        Some(String::from(
            "keep.example.unevidenced/v1: required capability has no evidence rows"
        ))
    );
    Ok(())
}

const NESTED_ROW: &str =
    "keep.example.required/v1\ttests/example/nested_laws.rs\tan_existing_law\n";

#[test]
fn a_law_in_a_module_its_test_crate_registers_by_path_is_admitted() -> Result<(), GoldenError> {
    let tree = Tree::new("evidence-registered-path", NESTED_ROW)?;
    tree.write("tests/example/nested_laws.rs", LAWS)?;
    tree.write(
        "tests/example.rs",
        "#[path = \"example/suite.rs\"]\nmod suite;\n",
    )?;
    tree.write(
        "tests/example/suite.rs",
        "#[cfg(any(target_os = \"linux\", target_os = \"macos\"))]\n#[path = \"nested_laws.rs\"]\nmod nested_laws;\n",
    )?;
    assert!(tree.check().is_ok(), "a registered law module must admit");
    Ok(())
}

#[test]
fn a_law_in_a_module_its_test_crate_registers_by_name_is_admitted() -> Result<(), GoldenError> {
    let tree = Tree::new("evidence-registered-name", NESTED_ROW)?;
    tree.write("tests/example/nested_laws.rs", LAWS)?;
    tree.write(
        "tests/example.rs",
        "#[path = \"example/suite.rs\"]\nmod suite;\n",
    )?;
    tree.write("tests/example/suite.rs", "pub(crate) mod nested_laws;\n")?;
    assert!(
        tree.check().is_ok(),
        "a plainly declared law module must admit"
    );
    Ok(())
}

#[test]
fn a_law_whose_module_line_was_removed_is_refused() -> Result<(), GoldenError> {
    let tree = Tree::new("evidence-unregistered", NESTED_ROW)?;
    tree.write("tests/example/nested_laws.rs", LAWS)?;
    tree.write(
        "tests/example.rs",
        "#[path = \"example/suite.rs\"]\nmod suite;\n",
    )?;
    tree.write(
        "tests/example/suite.rs",
        "// mod nested_laws;\nmod other;\n",
    )?;
    assert_eq!(
        violation(tree.check()),
        Some(String::from(
            "keep.example.required/v1: tests/example/nested_laws.rs is not a module of test crate tests/example.rs, so an_existing_law is never compiled"
        ))
    );
    Ok(())
}

#[test]
fn a_law_file_without_its_test_crate_root_is_refused() -> Result<(), GoldenError> {
    let tree = Tree::new("evidence-no-root", NESTED_ROW)?;
    tree.write("tests/example/nested_laws.rs", LAWS)?;
    assert_eq!(
        violation(tree.check()),
        Some(String::from(
            "keep.example.required/v1: tests/example/nested_laws.rs is not a module of test crate tests/example.rs, so an_existing_law is never compiled"
        ))
    );
    Ok(())
}

#[path = "block_comment_tests.rs"]
mod block_comment_tests;
