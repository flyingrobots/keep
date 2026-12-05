//! The adapter-author page shows the same example the doctest of
//! `src/store/read_laws/mod.rs` compiles and runs.
//!
//! Size: small; both sources are compiled into the test. Subject: static
//! evidence about two files, not product behaviour. The doctest is what
//! shows the example works; this law shows the page did not drift from it.

const MODULE: &str = include_str!("../../src/store/read_laws/mod.rs");
const PAGE: &str = include_str!("../../docs/architecture/content-store/read-laws.md");

/// One line of the module source without its inner-doc comment marker.
fn uncommented(line: &str) -> &str {
    line.strip_prefix("//! ")
        .or_else(|| line.strip_prefix("//!"))
        .unwrap_or(line)
}

/// The lines of the first fenced block that `opening` starts.
fn fenced_block<'source>(
    lines: impl Iterator<Item = &'source str>,
    opening: &str,
) -> Vec<&'source str> {
    lines
        .skip_while(|line| *line != opening)
        .skip(1)
        .take_while(|line| *line != "```")
        .collect()
}

#[test]
fn the_page_example_is_the_doctest_source() {
    let doctest = fenced_block(MODULE.lines().map(uncommented), "```");
    let page = fenced_block(PAGE.lines(), "```rust");
    assert_eq!(page, doctest);
    assert!(
        doctest.len() > 30,
        "the doctest block was not found: {} lines",
        doctest.len()
    );
}
