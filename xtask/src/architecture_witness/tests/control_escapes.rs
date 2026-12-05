//! A private law for the profile's control-character escapes.
//!
//! No field of record version `1.0.0` admits a control character, so no
//! witness contains one of these escapes and no golden fixture can show
//! them. The writer and the parser still implement the profile's whole
//! string rule; this law holds those arms to hand-written bytes.

use super::super::canonical_json::JsonValue;
use super::super::canonical_json_parser::parse;
use super::Law;

/// Oracle: RFC 8785 section 3.2.2.2, applied by hand. U+007F and U+0085
/// have no escape and are written as their UTF-8 bytes.
#[test]
fn control_characters_are_written_and_read_by_the_profile_string_rule() -> Law {
    let value = JsonValue::string("\u{0}\u{8}\t\n\u{b}\u{c}\r\u{1f}\u{7f}\u{85}");
    let expected = "\"\\u0000\\b\\t\\n\\u000b\\f\\r\\u001f\u{7f}\u{85}\"";
    assert_eq!(String::from_utf8(value.to_canonical_bytes())?, expected);
    assert_eq!(parse(expected.as_bytes()), Ok(value));
    Ok(())
}
