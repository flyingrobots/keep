//! Generated-description laws for the section extractor. A fixed-seed
//! generator stitches descriptions from fragments that exercise headings,
//! fences, comments, list items, `none:` statements, CRLF and whitespace.

use super::{SectionKind, extract};

const FRAGMENTS: [&str; 24] = [
    "## Changelog",
    "##   changelog  ",
    "## Problem",
    "# Title",
    "### Detail",
    "```",
    "~~~~",
    "```rust",
    "<!-- comment -->",
    "<!--",
    "-->",
    "- item",
    "* item",
    "1. item",
    "none: reason",
    "None:",
    "plain text",
    "   indented text   ",
    "",
    "",
    "\t",
    "## Changelog trailing words",
    "    ## indented heading",
    "text with `code` and ## inline",
];
const CASES: u32 = 4_096;
const MINIMUM_ENTRIES: u32 = 256;

/// A 64-bit linear congruential generator with Knuth's MMIX constants.
struct Generator(u64);

impl Generator {
    fn next(&mut self) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0.wrapping_shr(33)).unwrap_or(0)
    }

    fn body(&mut self) -> String {
        let lines = self.next() % 24;
        let mut body = String::new();
        for _ in 0..lines {
            let fragment = self
                .next()
                .checked_rem(FRAGMENTS.len())
                .and_then(|index| FRAGMENTS.get(index));
            body.push_str(fragment.unwrap_or(&""));
            body.push_str(if self.next().is_multiple_of(5) {
                "\r\n"
            } else {
                "\n"
            });
        }
        body
    }
}

#[test]
fn every_extracted_text_is_normalized() {
    let mut generator = Generator(383);
    for _ in 0..CASES {
        let body = generator.body();
        let Some(text) = extract(&body) else {
            continue;
        };
        let text = text.as_str();
        assert!(!text.contains('\r'), "{body:?}");
        assert!(!text.contains("\n\n\n"), "{body:?}");
        assert!(!text.starts_with('\n') && !text.ends_with('\n'), "{body:?}");
        assert!(
            text.split('\n').all(|line| line.trim_end() == line),
            "{body:?}"
        );
    }
}

#[test]
fn crlf_and_lf_descriptions_extract_the_same_text() {
    let mut generator = Generator(460);
    for _ in 0..CASES {
        let body = generator.body().replace("\r\n", "\n");
        assert_eq!(
            extract(&body),
            extract(&body.replace('\n', "\r\n")),
            "{body:?}"
        );
    }
}

#[test]
fn a_readable_section_text_extracts_to_itself_under_its_heading() {
    let mut generator = Generator(461);
    let mut entries = 0_u32;
    for _ in 0..CASES {
        let body = generator.body();
        let Some(text) = extract(&body) else {
            continue;
        };
        match text.kind() {
            SectionKind::Malformed(_) => continue,
            SectionKind::Entry => entries = entries.saturating_add(1),
            SectionKind::Missing | SectionKind::Empty | SectionKind::NoEntry => {}
        }
        let reextracted = extract(&format!("## Changelog\n\n{}\n", text.as_str()));
        assert_eq!(reextracted.as_ref(), Some(&text), "{body:?}");
    }
    assert!(
        entries >= MINIMUM_ENTRIES,
        "only {entries} generated entries"
    );
}
