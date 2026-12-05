//! This module owns the lexical laws the import scan depends on.

use super::{RustToken, RustTokenError, UnterminatedConstruct, tokens};

fn identifiers(source: &str) -> Vec<String> {
    tokens(source)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|token| match token {
            RustToken::Identifier(name) => Some(name),
            _ => None,
        })
        .collect()
}

#[test]
fn a_lifetime_does_not_open_a_character_literal() {
    assert_eq!(
        identifiers("fn f<'a>(x: &'a str) -> &'a str { x }"),
        ["fn", "f", "x", "str", "str", "x"]
    );
}

#[test]
fn character_literals_hide_quotes_and_escapes() {
    assert_eq!(
        identifiers(r"let a = '\''; let b = '{'; let c = b'\\'; let d = '\u{41}'; end"),
        ["let", "a", "let", "b", "let", "c", "let", "d", "end"]
    );
}

#[test]
fn nested_block_comments_end_only_at_the_outer_close() {
    assert_eq!(identifiers("a /* b /* c */ d */ e"), ["a", "e"]);
}

#[test]
fn raw_strings_end_only_at_their_own_hash_count() {
    assert_eq!(
        tokens("r##\"a \"# b\"## c").ok(),
        Some(vec![
            RustToken::StringLiteral("a \"# b".to_owned()),
            RustToken::Identifier("c".to_owned())
        ])
    );
}

#[test]
fn byte_and_c_strings_are_literals_not_identifiers() {
    assert_eq!(
        identifiers("b\"use x\" c\"use y\" br#\"use z\"# end"),
        ["end"]
    );
}

#[test]
fn a_raw_identifier_denotes_its_bare_name_and_is_never_a_keyword() {
    let tokens = tokens("r#use use").unwrap_or_default();
    let read: Vec<(Option<&str>, Option<&str>)> = tokens
        .iter()
        .map(|token| (token.name(), token.keyword()))
        .collect();
    assert_eq!(read, [(Some("use"), None), (Some("use"), Some("use"))]);
}

#[test]
fn an_unterminated_block_comment_is_refused_at_its_opening() {
    assert_eq!(
        tokens("ab /* open"),
        Err(RustTokenError {
            construct: UnterminatedConstruct::BlockComment,
            offset: 3
        })
    );
}

#[test]
fn an_unterminated_raw_string_is_refused_at_its_opening() {
    assert_eq!(
        tokens("r#\"open\""),
        Err(RustTokenError {
            construct: UnterminatedConstruct::RawStringLiteral,
            offset: 0
        })
    );
}

#[test]
fn a_character_literal_broken_by_a_newline_is_refused() {
    assert_eq!(
        tokens("'\\\n"),
        Err(RustTokenError {
            construct: UnterminatedConstruct::CharacterLiteral,
            offset: 0
        })
    );
}

#[test]
fn a_raw_lifetime_is_one_opaque_token_and_never_a_keyword() {
    assert_eq!(
        identifiers("fn f<'r#use>(x: &'r#use str) { 'r'; 'r#mod: loop {} }"),
        ["fn", "f", "x", "str", "loop"]
    );
}
