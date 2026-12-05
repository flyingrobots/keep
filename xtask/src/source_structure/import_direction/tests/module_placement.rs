//! This module owns the laws for where a `mod` declaration's file is found.
//!
//! Oracle: the Rust reference's rules for `#[path]` and module files, with
//! each expected file stated by hand.

use super::{names, observed};

/// A dormant `#[path]` back to the declaring file is valid Rust that would
/// load the same file under an ever-longer module path.
#[test]
fn a_module_that_loads_its_own_declaring_file_is_refused_and_terminates() {
    let pipeline = "#[cfg(any())]\n#[path = \"pipeline.rs\"]\nmod dormant;\n";
    assert_eq!(
        observed(&[("src/pipeline.rs", pipeline)]),
        names(&[(
            "refused",
            "module `crate::pipeline::dormant` declared in `src/pipeline.rs` loads \
             `src/pipeline.rs`, which is already being loaded above it"
        )])
    );
}

#[test]
fn a_module_that_loads_an_ancestor_file_through_a_child_is_refused() {
    let pipeline = "mod child;\n";
    let child = "#[cfg(any())]\n#[path = \"../pipeline.rs\"]\nmod back;\n";
    assert_eq!(
        observed(&[
            ("src/pipeline.rs", pipeline),
            ("src/pipeline/child.rs", child)
        ]),
        names(&[(
            "refused",
            "module `crate::pipeline::child::back` declared in `src/pipeline/child.rs` \
             loads `src/pipeline.rs`, which is already being loaded above it"
        )])
    );
}

#[test]
fn one_file_may_be_loaded_by_two_separate_branches() {
    let pipeline = "#[path = \"shared.rs\"]\nmod first;\n";
    let store = "#[path = \"shared.rs\"]\nmod second;\n";
    assert_eq!(
        observed(&[
            ("src/pipeline.rs", pipeline),
            ("src/store.rs", store),
            ("src/shared.rs", "use crate::Policy;\n")
        ]),
        names(&[("src/shared.rs", "Policy")])
    );
}

#[test]
fn an_escape_in_a_path_attribute_is_decoded_before_the_file_is_sought() {
    let pipeline = "#[path = \"\\x66oo\\u{2e}rs\"]\nmod escaped;\n";
    assert_eq!(
        observed(&[
            ("src/pipeline.rs", pipeline),
            ("src/foo.rs", "use crate::Policy;\n")
        ]),
        names(&[("src/foo.rs", "Policy")])
    );
}

#[test]
fn a_raw_string_path_attribute_is_taken_verbatim() {
    let pipeline = "#[path = r\"x66oo.rs\"]\nmod verbatim;\n";
    assert_eq!(
        observed(&[
            ("src/pipeline.rs", pipeline),
            ("src/x66oo.rs", "use crate::ReadError;\n")
        ]),
        names(&[("src/x66oo.rs", "ReadError")])
    );
}

#[test]
fn a_path_attribute_inside_an_inline_module_starts_at_that_modules_directory() {
    let pipeline = "mod suite {\n    #[path = \"cases.rs\"]\n    mod cases;\n}\n";
    assert_eq!(
        observed(&[
            ("src/pipeline.rs", pipeline),
            ("src/pipeline/suite/cases.rs", "use crate::Policy;\n")
        ]),
        names(&[("src/pipeline/suite/cases.rs", "Policy")])
    );
}

#[test]
fn a_path_attribute_inside_an_inline_module_of_a_directory_owner_omits_the_file_stem() {
    let pipeline = "mod inner;\n";
    let inner = "mod suite {\n    #[path = \"cases.rs\"]\n    mod cases;\n}\n";
    assert_eq!(
        observed(&[
            ("src/pipeline.rs", pipeline),
            ("src/pipeline/inner/mod.rs", inner),
            ("src/pipeline/inner/suite/cases.rs", "use crate::Policy;\n")
        ]),
        names(&[("src/pipeline/inner/suite/cases.rs", "Policy")])
    );
}

/// An absolute `#[path]` names a file outside the repository; joining it
/// under the declaring directory would read a different, tracked file.
#[test]
fn an_absolute_path_attribute_is_refused_and_not_rebased() {
    let pipeline = "#[path = \"/custom.rs\"]\nmod rooted;\n";
    assert_eq!(
        observed(&[
            ("src/pipeline.rs", pipeline),
            ("src/custom.rs", "use crate::Policy;\n")
        ]),
        names(&[(
            "refused",
            "module `crate::pipeline::rooted` declared in `src/pipeline.rs` has the \
             absolute path `/custom.rs`, which the law does not follow"
        )])
    );
}

/// An inline adapter module is the same ownership boundary as a file-backed
/// one: its body is never admitted, so a dormant child needs no file.
#[test]
fn an_inline_adapter_module_is_not_descended_into() {
    let root = "mod adapters {\n    #[cfg(any())]\n    mod dormant;\n    pub struct Policy;\n}\n\
        mod authenticated_read;\nmod layout;\nmod pipeline;\nmod reference;\nmod store;\n";
    let pipeline = "use crate::adapters::Policy;\n";
    assert_eq!(
        observed(&[("src/lib.rs", root), ("src/pipeline.rs", pipeline)]),
        names(&[("src/pipeline.rs", "Policy")])
    );
}
