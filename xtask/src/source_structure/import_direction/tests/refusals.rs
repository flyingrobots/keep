//! This module owns the laws for sources the import law refuses to guess at.

use super::super::import_direction_error::ImportDirectionError;
use super::super::module_path::ModulePath;
use super::super::module_source::ModuleSourceError;
use super::super::rust_token::{RustTokenError, UnterminatedConstruct};
use super::super::{SOURCE_BYTE_LIMIT, observed_adapter_imports, source_text};
use super::crate_with;
use std::collections::BTreeMap;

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
fn a_crate_that_does_not_declare_the_reference_store_is_not_refused_for_it() {
    let root = "mod adapters;\nmod authenticated_read;\nmod pipeline;\nmod store;\n";
    assert_eq!(refusal(&[("src/lib.rs", root)]), None);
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
    assert_eq!(
        refused,
        Some(ImportDirectionError::ModuleFile {
            declared_in: "src/reference.rs".to_owned(),
            module: ModulePath::from_segments(vec!["reference".to_owned(), "twice".to_owned()]),
            candidates: vec![
                "src/reference/twice.rs".to_owned(),
                "src/reference/twice/mod.rs".to_owned()
            ],
        })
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

#[test]
fn a_closing_brace_that_closes_nothing_is_refused() {
    assert_eq!(
        refusal(&[("src/store.rs", "fn f() {}\n}\n")]),
        Some(ImportDirectionError::ModuleSource {
            file: "src/store.rs".to_owned(),
            source: ModuleSourceError::UnbalancedBraces,
        })
    );
}

#[test]
fn a_path_attribute_on_an_inline_module_is_refused() {
    let store = "#[path = \"elsewhere\"]\nmod inline {}\n";
    assert_eq!(
        refusal(&[("src/store.rs", store)]),
        Some(ImportDirectionError::ModuleSource {
            file: "src/store.rs".to_owned(),
            source: ModuleSourceError::PathAttributeOnInlineModule,
        })
    );
}

#[test]
fn inline_modules_nested_past_the_depth_limit_are_refused() {
    let store = format!("{}{}", "mod m {".repeat(17), "}".repeat(17));
    assert_eq!(
        refusal(&[("src/store.rs", &store)]),
        Some(ImportDirectionError::ModuleSource {
            file: "src/store.rs".to_owned(),
            source: ModuleSourceError::InlineModulesTooDeep,
        })
    );
}

#[test]
fn one_module_placed_in_two_files_is_refused() {
    let store = "#[path = \"first.rs\"]\nmod twin;\n#[path = \"second.rs\"]\nmod twin;\n";
    assert_eq!(
        refusal(&[
            ("src/store.rs", store),
            ("src/first.rs", ""),
            ("src/second.rs", "")
        ]),
        Some(ImportDirectionError::ModuleDeclaredTwice {
            module: ModulePath::from_segments(vec!["store".to_owned(), "twin".to_owned()]),
        })
    );
}

#[test]
fn a_crate_without_its_root_file_is_refused() {
    assert_eq!(
        observed_adapter_imports(&BTreeMap::new()).err(),
        Some(ImportDirectionError::SourceMissing {
            file: "src/lib.rs".to_owned()
        })
    );
}

#[test]
fn a_source_one_byte_past_the_bound_is_refused() {
    let length = usize::try_from(SOURCE_BYTE_LIMIT).map_or(usize::MAX, |limit| limit + 1);
    assert_eq!(
        source_text("src/large.rs", vec![b' '; length]),
        Err(ImportDirectionError::SourceTooLarge {
            file: "src/large.rs".to_owned(),
            maximum: 1_048_576,
        })
    );
}

#[test]
fn a_source_exactly_at_the_bound_is_admitted() {
    let length = usize::try_from(SOURCE_BYTE_LIMIT).unwrap_or(usize::MAX);
    assert_eq!(
        source_text("src/full.rs", vec![b' '; length]).map(|text| text.len()),
        Ok(length)
    );
}

#[test]
fn a_source_that_is_not_utf8_is_refused() {
    assert_eq!(
        source_text("src/binary.rs", vec![0xff]),
        Err(ImportDirectionError::SourceEncoding {
            file: "src/binary.rs".to_owned()
        })
    );
}

/// The refusal fires for the macro and for any import named `include`, so
/// its text must be true of both.
#[test]
fn the_include_refusal_message_is_true_of_the_macro_and_of_an_import() {
    let error = ImportDirectionError::IncludedSource {
        file: "src/store.rs".to_owned(),
    };
    assert_eq!(
        error.to_string(),
        "governed source `src/store.rs` invokes `include!` or imports an item named \
         `include`; the law refuses both, because it cannot read spliced source or \
         tell such an item from the macro"
    );
}

/// A group of `leaves` names under a 63-segment prefix. Expanding it costs
/// 63 segments for the prefix and 64 for each leaf.
fn wide_use(leaves: usize) -> String {
    let prefix = vec!["p"; 63].join("::");
    let group = vec!["x"; leaves].join(", ");
    format!("use {prefix}::{{{group}}};\n")
}

#[test]
fn a_use_item_that_expands_to_the_segment_bound_is_admitted() {
    assert_eq!(refusal(&[("src/store.rs", &wide_use(63))]), None);
}

#[test]
fn a_use_item_that_expands_past_the_segment_bound_is_refused() {
    let refused = refusal(&[("src/store.rs", &wide_use(64))]);
    assert_eq!(
        refused.map(|error| error.to_string()),
        Some(
            "crate source `src/store.rs` has a `use` item that expands past 4096 path segments"
                .to_owned()
        )
    );
}
