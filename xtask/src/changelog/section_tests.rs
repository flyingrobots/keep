use super::{MalformedSection, SectionKind, extract, section_kind};

const LIST_BODY: &str = include_str!("fixtures/section/list.body.txt");
const LIST_SECTION: &str = include_str!("fixtures/section/list.section.txt");
const PARAGRAPH_BODY: &str = include_str!("fixtures/section/paragraph.body.txt");
const PARAGRAPH_SECTION: &str = include_str!("fixtures/section/paragraph.section.txt");
const NONE_BODY: &str = include_str!("fixtures/section/none.body.txt");
const NONE_SECTION: &str = include_str!("fixtures/section/none.section.txt");
const EMPTY_BODY: &str = include_str!("fixtures/section/empty.body.txt");

fn golden(body: &str) -> Option<String> {
    extract(body).map(|text| format!("{}\n", text.as_str()))
}

#[test]
fn a_list_entry_is_extracted_byte_for_byte() {
    assert_eq!(golden(LIST_BODY).as_deref(), Some(LIST_SECTION));
    assert_eq!(section_kind(LIST_BODY), SectionKind::Entry);
}

#[test]
fn a_paragraph_entry_is_extracted_byte_for_byte_and_keeps_fenced_headings() {
    assert_eq!(golden(PARAGRAPH_BODY).as_deref(), Some(PARAGRAPH_SECTION));
    assert_eq!(section_kind(PARAGRAPH_BODY), SectionKind::Entry);
}

#[test]
fn a_none_statement_is_no_entry_in_any_letter_case() {
    assert_eq!(golden(NONE_BODY).as_deref(), Some(NONE_SECTION));
    assert_eq!(section_kind(NONE_BODY), SectionKind::NoEntry);
    assert_eq!(
        section_kind("## Changelog\n\nnONe:   docs only\n"),
        SectionKind::NoEntry
    );
}

#[test]
fn a_comment_only_section_is_empty() {
    assert_eq!(golden(EMPTY_BODY).as_deref(), Some("\n"));
    assert_eq!(section_kind(EMPTY_BODY), SectionKind::Empty);
}

#[test]
fn a_description_without_the_heading_has_no_section() {
    assert_eq!(section_kind("## Problem\n\nText.\n"), SectionKind::Missing);
    assert_eq!(section_kind(""), SectionKind::Missing);
    assert_eq!(
        section_kind("### Changelog\n\n- deeper heading\n"),
        SectionKind::Missing
    );
    assert_eq!(
        section_kind("```\n## Changelog\n- fenced\n```\n"),
        SectionKind::Missing
    );
}

#[test]
fn a_crlf_description_extracts_the_same_text_as_its_lf_form() {
    let crlf = PARAGRAPH_BODY.replace('\n', "\r\n");
    assert_eq!(golden(&crlf).as_deref(), Some(PARAGRAPH_SECTION));
}

#[test]
fn trailing_whitespace_and_heading_padding_do_not_change_the_text() {
    let padded = LIST_BODY
        .replace("\n## Changelog\n", "\n##   changelog   \n")
        .replace("section.\n", "section.   \n");
    assert_eq!(golden(&padded).as_deref(), Some(LIST_SECTION));
}

#[test]
fn a_section_that_is_not_last_ends_at_the_next_level_two_heading() {
    let body = "## Changelog\n\n- First.\n\n## Tests\n\n- not an entry\n";
    assert_eq!(golden(body).as_deref(), Some("- First.\n"));
}

#[test]
fn a_bare_level_one_heading_ends_the_section() {
    let body = "## Changelog\n\n- First.\n#\nafter\n";
    assert_eq!(golden(body).as_deref(), Some("- First.\n"));
}

#[test]
fn unreadable_sections_are_classified_with_their_reason() {
    for (body, reason) in [
        (
            "## Changelog\n\n```\nopen fence\n",
            MalformedSection::UnclosedFence,
        ),
        (
            "## Changelog\n\n- entry <!-- never closed\n",
            MalformedSection::UnterminatedComment,
        ),
        (
            "## Changelog\n\n- entry\n### Detail\n",
            MalformedSection::NestedHeading,
        ),
        (
            "## Changelog\n\nnone: reason\n- but an entry\n",
            MalformedSection::EntriesAfterNone,
        ),
        (
            "## Changelog\n\nnone: reason\n\nmore text\n",
            MalformedSection::EntriesAfterNone,
        ),
    ] {
        assert_eq!(section_kind(body), SectionKind::Malformed(reason), "{body}");
    }
}

#[test]
fn a_none_prefix_without_a_reason_is_empty() {
    assert_eq!(section_kind("## Changelog\n\nnone:\n"), SectionKind::Empty);
}

#[test]
fn a_comment_inside_an_entry_is_removed() {
    let body = "## Changelog\n\n- Kept <!-- dropped --> text.\n";
    assert_eq!(golden(body).as_deref(), Some("- Kept  text.\n"));
}
