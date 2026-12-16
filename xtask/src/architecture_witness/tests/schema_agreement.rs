//! Structural laws that hold the published JSON Schema to the decoder.
//!
//! These laws compare names and vocabularies: every member the decoder
//! admits is declared and required by the schema, and the schema declares no
//! other. `schema_constraints.rs` compares every other keyword with the
//! decoder's constants, and the documentation-integrity check validates
//! result lines against the schema with a pinned Draft 2020-12 validator.

use serde_json::Value;

use super::super::witness_encoding::{
    COMMIT_MEMBERS, EXCEPTION_MEMBERS, LIMITATION_MEMBERS, VIOLATION_MEMBERS, WITNESS_MEMBERS,
};
use super::super::{
    JSON_MAXIMUM_INTEGER, LimitationKind, TreeState, WITNESS_FORMAT, WITNESS_FORMAT_VERSION,
};
use super::Law;

const SCHEMA: &str = include_str!(
    "../../../../docs/formats/architecture-witness/keep.architecture.witness.schema.json"
);
/// The members every Parley-vous line carries (specification v0.3, 1.3),
/// with `value`, which holds a tool's result.
const LINE_MEMBERS: [&str; 6] = ["event", "t", "seq", "run", "value", "_schema"];
/// The names an object declares and the names it requires.
type Declared = (Vec<String>, Vec<String>);
/// Where the witness object sits in the line's schema.
const WITNESS: &str = "/properties/value";

/// The schema value at a JSON Pointer.
fn at(pointer: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let schema = crate::repository_json::parse(SCHEMA)?;
    schema
        .pointer(pointer)
        .cloned()
        .ok_or_else(|| format!("the schema has nothing at {pointer}").into())
}

/// The names under `properties` and in `required` at a pointer, each sorted.
fn declared(pointer: &str) -> Result<Declared, Box<dyn std::error::Error>> {
    let mut properties = at(&format!("{pointer}/properties"))?
        .as_object()
        .ok_or("properties is not an object")?
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    let mut required = at(&format!("{pointer}/required"))?
        .as_array()
        .ok_or("required is not an array")?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    properties.sort();
    required.sort();
    Ok((properties, required))
}

/// The names a closed object must both declare and require, sorted.
fn both(names: &[&str]) -> Declared {
    let mut sorted = names
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>();
    sorted.sort();
    (sorted.clone(), sorted)
}

#[test]
fn the_schema_declares_exactly_the_witness_members_the_decoder_admits() -> Law {
    assert_eq!(declared(WITNESS)?, both(&WITNESS_MEMBERS));
    Ok(())
}

#[test]
fn the_schema_declares_exactly_the_checked_commit_members() -> Law {
    assert_eq!(
        declared(&format!("{WITNESS}/properties/checked_commit"))?,
        both(&COMMIT_MEMBERS)
    );
    Ok(())
}

#[test]
fn the_schema_declares_exactly_the_exception_members() -> Law {
    assert_eq!(
        declared(&format!("{WITNESS}/properties/exceptions_used/items"))?,
        both(&EXCEPTION_MEMBERS)
    );
    Ok(())
}

#[test]
fn the_schema_declares_exactly_the_limitation_members() -> Law {
    assert_eq!(
        declared(&format!("{WITNESS}/properties/known_limitations/items"))?,
        both(&LIMITATION_MEMBERS)
    );
    Ok(())
}

#[test]
fn the_schema_declares_exactly_the_violation_members() -> Law {
    assert_eq!(
        declared(&format!("{WITNESS}/properties/violations/items"))?,
        both(&VIOLATION_MEMBERS)
    );
    Ok(())
}

#[test]
fn the_schema_pins_the_record_name_and_version_twice() -> Law {
    let pinned = [
        at(&format!("{WITNESS}/properties/format/const"))?,
        at(&format!("{WITNESS}/properties/format_version/const"))?,
        at("/properties/_schema/properties/id/const")?,
        at("/properties/_schema/properties/version/const")?,
    ];
    assert_eq!(
        pinned,
        [
            WITNESS_FORMAT,
            WITNESS_FORMAT_VERSION,
            WITNESS_FORMAT,
            WITNESS_FORMAT_VERSION
        ]
    );
    Ok(())
}

#[test]
fn the_schema_lists_the_words_the_decoder_admits() -> Law {
    let tree = at(&format!(
        "{WITNESS}/properties/checked_commit/properties/tree/enum"
    ))?;
    let kind = at(&format!(
        "{WITNESS}/properties/known_limitations/items/properties/kind/enum"
    ))?;
    assert_eq!(
        tree,
        Value::from(TreeState::WORDS.map(|(_, word)| word).to_vec())
    );
    assert_eq!(
        kind,
        Value::from(LimitationKind::WORDS.map(|(_, word)| word).to_vec())
    );
    Ok(())
}

#[test]
fn the_schema_bounds_the_rule_version_as_the_decoder_does() -> Law {
    let maximum = at(&format!("{WITNESS}/properties/rule_version/maximum"))?;
    assert_eq!(maximum, Value::from(u32::MAX));
    assert!(u64::from(u32::MAX) <= JSON_MAXIMUM_INTEGER);
    Ok(())
}

#[test]
fn the_schema_requires_the_parley_vous_line_members() -> Law {
    let (_, required) = declared("")?;
    assert_eq!(required, both(&LINE_MEMBERS).1);
    assert_eq!(at("/properties/event/const")?, "result");
    Ok(())
}

/// No member of the record shares a name with a member of the line.
#[test]
fn no_witness_member_is_named_like_a_parley_vous_line_member() {
    let reserved = ["inv", "session", "tool", "v"];
    let clashes = WITNESS_MEMBERS
        .iter()
        .chain(&COMMIT_MEMBERS)
        .chain(&EXCEPTION_MEMBERS)
        .chain(&LIMITATION_MEMBERS)
        .chain(&VIOLATION_MEMBERS)
        .filter(|name| LINE_MEMBERS.contains(name) || reserved.contains(name))
        .collect::<Vec<_>>();
    assert_eq!(clashes, Vec::<&&str>::new());
}
