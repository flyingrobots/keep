//! This module owns the laws for sources the import law refuses to guess at.

use super::super::import_direction_error::ImportDirectionError;
use super::super::module_path::ModulePath;
use super::super::module_source::ModuleSourceError;
use super::super::observed_adapter_imports;
use super::super::rust_token::{RustTokenError, UnterminatedConstruct};
use super::crate_with;

fn refusal(overrides: &[(&str, &str)]) -> Option<ImportDirectionError> {
    observed_adapter_imports(&crate_with(overrides)).err()
}

#[test]
fn a_crate_that_no_longer_declares_a_governed_module_is_refused() {
    let root = "mod adapters;\nmod authenticated_read;\nmod pipeline;\nmod store;\n";
    assert_eq!(
        refusal(&[("src/lib.rs", root)]),
        Some(ImportDirectionError::GovernedModuleMissing {
            module: "reference"
        })
    );
}

#[test]
fn a_crate_that_no_longer_declares_the_adapter_module_is_refused() {
    let root = "mod authenticated_read;\nmod pipeline;\nmod reference;\nmod store;\n";
    assert_eq!(
        refusal(&[("src/lib.rs", root)]),
        Some(ImportDirectionError::AdapterModuleMissing { module: "adapters" })
    );
}

#[test]
fn a_declared_module_without_a_file_is_refused_with_its_candidates() {
    assert_eq!(
        refusal(&[("src/reference.rs", "mod absent;\n")]),
        Some(ImportDirectionError::ModuleFile {
            declared_in: "src/reference.rs".to_owned(),
            module: ModulePath::from_segments(vec!["reference".to_owned(), "absent".to_owned()]),
            candidates: vec![
                "src/reference/absent.rs".to_owned(),
                "src/reference/absent/mod.rs".to_owned()
            ],
        })
    );
}

#[test]
fn a_module_with_two_candidate_files_is_refused() {
    let refused = refusal(&[
        ("src/reference.rs", "mod twice;\n"),
        ("src/reference/twice.rs", ""),
        ("src/reference/twice/mod.rs", ""),
    ]);
    assert!(
        matches!(refused, Some(ImportDirectionError::ModuleFile { ref candidates, .. })
            if candidates.len() == 2),
        "{refused:?}"
    );
}

#[test]
fn an_unterminated_string_is_refused_at_its_opening_offset() {
    assert_eq!(
        refusal(&[("src/store.rs", "const A: &str = \"open;\n")]),
        Some(ImportDirectionError::Token {
            file: "src/store.rs".to_owned(),
            source: RustTokenError {
                construct: UnterminatedConstruct::StringLiteral,
                offset: 16,
            },
        })
    );
}

#[test]
fn a_use_item_that_is_not_a_use_tree_is_refused() {
    let pipeline = "macro_rules! import { ($path:path) => { use $path; }; }\n";
    assert_eq!(
        refusal(&[("src/pipeline.rs", pipeline)]),
        Some(ImportDirectionError::ModuleSource {
            file: "src/pipeline.rs".to_owned(),
            source: ModuleSourceError::MalformedUse,
        })
    );
}

#[test]
fn a_governed_module_that_includes_unread_source_is_refused() {
    let reference = "include!(\"generated.rs\");\n";
    assert_eq!(
        refusal(&[("src/reference.rs", reference)]),
        Some(ImportDirectionError::IncludedSource {
            file: "src/reference.rs".to_owned()
        })
    );
}

#[test]
fn an_unclosed_inline_module_is_refused() {
    assert_eq!(
        refusal(&[("src/store.rs", "mod open {\n")]),
        Some(ImportDirectionError::ModuleSource {
            file: "src/store.rs".to_owned(),
            source: ModuleSourceError::UnbalancedBraces,
        })
    );
}
