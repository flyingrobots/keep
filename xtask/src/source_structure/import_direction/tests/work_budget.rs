//! This module owns the laws for the work budgets of the walk and of
//! name resolution.
//!
//! Each mesh is sized so that, without a budget, it finishes in well under a
//! second while doing more work than the budget admits. A law therefore
//! fails fast, at its assertion, on code that has no budget.

use super::{names, observed};

/// Seven sibling modules; `link(this, other)` is written once for every
/// other sibling. Without a budget a missing name is sought along every
/// ordering of the siblings, about 2,000 lookups.
fn mesh(link: impl Fn(usize, usize) -> String) -> String {
    let modules: Vec<String> = (0..7_usize)
        .map(|this| {
            let links: Vec<String> = (0..7_usize)
                .filter(|other| *other != this)
                .map(|other| link(this, other))
                .collect();
            format!("pub mod q{this} {{ {} }}\n", links.concat())
        })
        .collect();
    format!("pub struct LayoutId;\n{}", modules.concat())
}

#[test]
fn a_mesh_of_mutual_globs_is_refused_at_the_lookup_budget() {
    let layout = mesh(|_, other| format!("pub use super::q{other}::*; "));
    assert_eq!(
        observed(&[
            ("src/layout.rs", &layout),
            (
                "src/reference.rs",
                "fn f(_: crate::layout::q0::Missing) {}\n"
            )
        ]),
        names(&[(
            "refused",
            "resolving `crate::layout::q0::Missing` in `src/reference.rs` takes more \
             than 1000 lookups"
        )])
    );
}

#[test]
fn a_mesh_of_mutual_named_reexports_is_refused_at_the_lookup_budget() {
    let layout = mesh(|_, other| format!("pub use super::q{other}::Shared; "));
    assert_eq!(
        observed(&[
            ("src/layout.rs", &layout),
            ("src/reference.rs", "use crate::layout::q0::Shared;\n")
        ]),
        names(&[(
            "refused",
            "resolving `crate::layout::q0::Shared` in `src/reference.rs` takes more \
             than 1000 lookups"
        )])
    );
}

/// Nine files, each declaring every later one twice by `#[path]`. No file
/// is below itself, so the ancestry guard admits all 6,561 loads.
#[test]
fn a_mesh_of_shared_files_is_refused_at_the_walk_budget() {
    let files: Vec<(String, String)> = (0..9_usize)
        .map(|this| {
            let declarations: Vec<String> = (this.saturating_add(1)..9)
                .map(|later| {
                    format!(
                        "#[path = \"w{later}.rs\"]\nmod a{later};\n\
                         #[path = \"w{later}.rs\"]\nmod b{later};\n"
                    )
                })
                .collect();
            (format!("src/w{this}.rs"), declarations.concat())
        })
        .collect();
    let mut overrides: Vec<(&str, &str)> = files
        .iter()
        .map(|(file, text)| (file.as_str(), text.as_str()))
        .collect();
    overrides.push((
        "src/layout.rs",
        "pub struct LayoutId;\n#[path = \"w0.rs\"]\nmod w0;\n",
    ));
    assert_eq!(
        observed(&overrides),
        names(&[("refused", "module tree loads more than 2000 module files")])
    );
}

/// The same shape one file smaller loads 3 + 6 + 1 files and passes.
#[test]
fn a_small_shared_file_layout_is_within_the_walk_budget() {
    let layout = "pub struct LayoutId;\n\
        #[path = \"shared.rs\"]\nmod first;\n#[path = \"shared.rs\"]\nmod second;\n";
    assert_eq!(
        observed(&[
            ("src/layout.rs", layout),
            ("src/shared.rs", "use crate::Policy;\n")
        ]),
        names(&[])
    );
}
