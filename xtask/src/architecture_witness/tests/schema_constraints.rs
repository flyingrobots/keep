//! Constraint laws that hold every keyword of the published JSON Schema to
//! the decoder's own constants.
//!
//! Subject: static/API agreement between two statements of one record. The
//! schema is reduced to its constraints: annotations (`$schema`, `$id`,
//! `title`, `description`) are dropped, `required` lists are sorted, and any
//! other keyword this law does not compare is refused. The result must equal
//! a schema built here from the decoder's constants: the byte bounds, the
//! hexadecimal lengths, the vocabularies, the member lists, the record name
//! and version, and the rule-version maximum. A keyword added to the schema
//! therefore fails these laws until it is compared here.
//!
//! The decoder bounds lengths in UTF-8 bytes and the schema's `maxLength`
//! counts characters, so equal numbers do not mean equal admission. The
//! intentional differences are fixtures under
//! `conformance/architecture-witness/v1/schema/`, with their own laws.

use serde_json::{Map, Value, json};

use super::super::checked_commit::COMMIT_HEX_LENGTHS;
use super::super::policy_digest::DIGEST_HEX_LENGTH;
use super::super::witness_encoding::{
    COMMIT_MEMBERS, EXCEPTION_MEMBERS, LIMITATION_MEMBERS, VIOLATION_MEMBERS, WITNESS_MEMBERS,
};
use super::super::witness_error::WitnessField;
use super::super::witness_text::{self, NAME_MAXIMUM_BYTES, PATH_MAXIMUM_BYTES};
use super::super::{LimitationKind, TreeState, WITNESS_FORMAT, WITNESS_FORMAT_VERSION};
use super::Law;

const SCHEMA: &str = include_str!(
    "../../../../docs/formats/architecture-witness/keep.architecture.witness.schema.json"
);
/// The dialect the schema must declare.
const DRAFT_2020_12: &str = "https://json-schema.org/draft/2020-12/schema";
/// Keywords that annotate and constrain nothing.
const ANNOTATIONS: [&str; 4] = ["$schema", "$id", "title", "description"];
/// Keywords whose values this law compares as written.
const COMPARED: [&str; 9] = [
    "type",
    "const",
    "enum",
    "pattern",
    "minLength",
    "maxLength",
    "minItems",
    "minimum",
    "maximum",
];
/// The members every Parley-vous result line carries, with `value`.
const LINE_MEMBERS: [&str; 6] = ["event", "t", "seq", "run", "value", "_schema"];
/// The regular expression the schema states for an ASCII Rust identifier,
/// which `witness_text::identifier` admits by hand.
const IDENTIFIER_PATTERN: &str = "^[A-Za-z_][A-Za-z0-9_]*$";

/// The constraints of `schema` at `pointer`, or the first keyword this law
/// does not know.
fn constraints(schema: &Value, pointer: &str) -> Result<Value, String> {
    let object = schema
        .as_object()
        .ok_or_else(|| format!("{pointer} is not a schema object"))?;
    let mut kept = Map::new();
    for (keyword, value) in object {
        let place = format!("{pointer}/{keyword}");
        let constraint = match keyword.as_str() {
            known if ANNOTATIONS.contains(&known) => continue,
            "properties" => properties(value, &place)?,
            "items" => constraints(value, &place)?,
            "required" => sorted_names(value, &place)?,
            known if COMPARED.contains(&known) => value.clone(),
            unknown => return Err(format!("{place}: `{unknown}` is not compared by this law")),
        };
        kept.insert(keyword.clone(), constraint);
    }
    Ok(Value::Object(kept))
}

/// The constraints of each subschema under `properties`.
fn properties(value: &Value, pointer: &str) -> Result<Value, String> {
    let members = value
        .as_object()
        .ok_or_else(|| format!("{pointer} is not an object"))?;
    let mut kept = Map::new();
    for (name, subschema) in members {
        kept.insert(
            name.clone(),
            constraints(subschema, &format!("{pointer}/{name}"))?,
        );
    }
    Ok(Value::Object(kept))
}

/// A `required` list as sorted strings.
fn sorted_names(value: &Value, pointer: &str) -> Result<Value, String> {
    let mut names = value
        .as_array()
        .ok_or_else(|| format!("{pointer} is not an array"))?
        .iter()
        .map(|name| name.as_str().map(str::to_owned))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| format!("{pointer} holds a name that is not a string"))?;
    names.sort();
    Ok(Value::from(names))
}

fn sorted(names: &[&str]) -> Value {
    let mut sorted = names.to_vec();
    sorted.sort_unstable();
    Value::from(sorted)
}

/// Non-empty text of at most `maximum` units.
fn text(maximum: usize) -> Value {
    json!({ "type": "string", "minLength": 1, "maxLength": maximum })
}

/// Lowercase hexadecimal of exactly one of `lengths` digits.
fn lower_hex(lengths: &[usize]) -> Value {
    let each = lengths
        .iter()
        .map(|length| format!("[0-9a-f]{{{length}}}"))
        .collect::<Vec<_>>();
    let pattern = match each.as_slice() {
        [one] => format!("^{one}$"),
        _ => format!("^({})$", each.join("|")),
    };
    json!({ "type": "string", "pattern": pattern })
}

fn words<Kind, const N: usize>(words: [(Kind, &'static str); N]) -> Value {
    json!({ "enum": words.map(|(_, word)| word).to_vec() })
}

fn object(members: &[&str], properties: &Value) -> Value {
    json!({ "type": "object", "required": sorted(members), "properties": properties })
}

fn array_of(items: &Value) -> Value {
    json!({ "type": "array", "items": items })
}

fn expected_findings() -> [(&'static str, Value); 3] {
    let (name, path) = (text(NAME_MAXIMUM_BYTES), text(PATH_MAXIMUM_BYTES));
    let exception = json!({
        "approving_adr": path, "file": path, "name": name, "owner": name, "retirement_issue": name
    });
    let limitation = json!({
        "corpus": name, "fixture": name, "kind": words(LimitationKind::WORDS)
    });
    let violation = json!({ "file": path, "name": name });
    [
        (
            "exceptions_used",
            array_of(&object(&EXCEPTION_MEMBERS, &exception)),
        ),
        (
            "known_limitations",
            array_of(&object(&LIMITATION_MEMBERS, &limitation)),
        ),
        (
            "violations",
            array_of(&object(&VIOLATION_MEMBERS, &violation)),
        ),
    ]
}

/// The witness schema the decoder's constants describe.
fn expected_witness() -> Value {
    let commit =
        json!({ "commit": lower_hex(&COMMIT_HEX_LENGTHS), "tree": words(TreeState::WORDS) });
    let module = json!({
        "type": "string", "pattern": IDENTIFIER_PATTERN, "maxLength": NAME_MAXIMUM_BYTES
    });
    let mut members = Map::from_iter([
        (
            "checked_commit".to_owned(),
            object(&COMMIT_MEMBERS, &commit),
        ),
        ("checker_version".to_owned(), text(NAME_MAXIMUM_BYTES)),
        ("format".to_owned(), json!({ "const": WITNESS_FORMAT })),
        (
            "format_version".to_owned(),
            json!({ "const": WITNESS_FORMAT_VERSION }),
        ),
        (
            "governed_modules".to_owned(),
            json!({ "type": "array", "minItems": 1, "items": module }),
        ),
        ("mechanism".to_owned(), text(NAME_MAXIMUM_BYTES)),
        ("policy_digest".to_owned(), lower_hex(&[DIGEST_HEX_LENGTH])),
        (
            "rule_version".to_owned(),
            json!({ "type": "integer", "minimum": 0, "maximum": u32::MAX }),
        ),
    ]);
    members.extend(expected_findings().map(|(name, schema)| (name.to_owned(), schema)));
    object(&WITNESS_MEMBERS, &Value::Object(members))
}

/// The result-line schema: the line's members, with the witness as `value`.
fn expected_line() -> Value {
    let identity = json!({ "id": { "const": WITNESS_FORMAT }, "version": { "const": WITNESS_FORMAT_VERSION } });
    let line = json!({
        "event": { "const": "result" }, "t": {}, "seq": {}, "run": {},
        "_schema": object(&["id", "version"], &identity), "value": expected_witness()
    });
    object(&LINE_MEMBERS, &line)
}

fn schema() -> Result<Value, Box<dyn std::error::Error>> {
    Ok(crate::repository_json::parse(SCHEMA)?)
}

#[test]
fn every_schema_constraint_equals_the_decoder_constant_it_states() -> Law {
    assert_eq!(constraints(&schema()?, "")?, expected_line());
    Ok(())
}

#[test]
fn the_schema_declares_json_schema_draft_2020_12() -> Law {
    assert_eq!(schema()?.get("$schema"), Some(&Value::from(DRAFT_2020_12)));
    Ok(())
}

/// Calibration: a keyword the law does not compare is refused, by name.
#[test]
fn a_schema_keyword_this_law_does_not_compare_is_refused() -> Law {
    for (keyword, value) in [
        ("additionalProperties", json!(false)),
        ("uniqueItems", json!(true)),
        ("format", json!("uri")),
    ] {
        let mut changed = schema()?;
        let violations = changed
            .pointer_mut("/properties/value/properties/violations")
            .and_then(Value::as_object_mut)
            .ok_or("the schema has no violations member")?;
        violations.insert(keyword.to_owned(), value);
        assert_eq!(
            constraints(&changed, ""),
            Err(format!(
                "/properties/value/properties/violations/{keyword}: `{keyword}` is not compared by this law"
            ))
        );
    }
    Ok(())
}

/// Calibration: a bound one unit away from the decoder's is a difference.
#[test]
fn a_schema_bound_that_differs_from_the_decoder_is_detected() -> Law {
    let mut changed = schema()?;
    let bound = changed
        .pointer_mut("/properties/value/properties/checker_version/maxLength")
        .ok_or("the schema has no checker version bound")?;
    *bound = Value::from(NAME_MAXIMUM_BYTES.saturating_add(1));
    assert_ne!(constraints(&changed, "")?, expected_line());
    Ok(())
}

/// Oracle: each sample's match against [`IDENTIFIER_PATTERN`] is stated by
/// hand; the decoder's hand-written identifier rule must agree.
#[test]
fn the_identifier_pattern_agrees_with_the_decoder_on_its_boundaries() {
    let samples = [
        ("a", true),
        ("_", true),
        ("Z9_", true),
        ("store", true),
        ("9a", false),
        ("a-b", false),
        ("a b", false),
        ("\u{e9}", false),
        ("", false),
    ];
    for (sample, matches) in samples {
        let admitted = witness_text::identifier(WitnessField::GovernedModules, sample).is_ok();
        assert_eq!(admitted, matches, "the identifier {sample:?}");
    }
}
