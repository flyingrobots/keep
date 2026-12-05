//! This module owns admitting bytes as a witness.
//!
//! Decoding parses the bytes under the canonical JSON profile, validates
//! the parsed value against the record's members and bounds, admits it
//! through the same checked constructors a caller uses, and last requires
//! the admitted value to re-encode to exactly the input.

use std::collections::{BTreeMap, BTreeSet};

use super::canonical_json::JsonValue;
use super::canonical_json_parser;
use super::checked_commit::{CheckedCommit, TreeState};
use super::exception_entry::ExceptionEntry;
use super::known_limitation::{KnownLimitation, LimitationKind};
use super::policy_claim::{self, PolicyClaim};
use super::policy_digest::PolicyDigest;
use super::violation::Violation;
use super::witness::{ArchitectureWitness, WitnessFindings};
use super::witness_decode_error::{JsonKind, WitnessDecodeError, WitnessObject};
use super::witness_encoding::{
    COMMIT_MEMBERS, EXCEPTION_MEMBERS, LIMITATION_MEMBERS, VIOLATION_MEMBERS, WITNESS_MEMBERS,
};
use super::witness_error::WitnessField;
use super::{WITNESS_FORMAT, WITNESS_FORMAT_VERSION, WITNESS_MAXIMUM_BYTES};

impl ArchitectureWitness {
    /// Admits the canonical bytes of one witness.
    ///
    /// Performs no I/O. Allocates at most a small multiple of the input,
    /// which is bounded before anything is parsed.
    ///
    /// # Errors
    ///
    /// Returns [`WitnessDecodeError`] for input over
    /// [`WITNESS_MAXIMUM_BYTES`], bytes outside the canonical JSON profile
    /// (trailing bytes, whitespace, duplicate or unordered members and every
    /// other noncanonical spelling), unknown or missing members, values of
    /// the wrong kind, another format or version, unsorted or repeated array
    /// items, and any field its checked constructor refuses.
    pub fn decode(input: &[u8]) -> Result<Self, WitnessDecodeError> {
        if input.len() > WITNESS_MAXIMUM_BYTES {
            return Err(WitnessDecodeError::ExceedsMaximum {
                maximum: WITNESS_MAXIMUM_BYTES,
                observed: input.len(),
            });
        }
        let witness = admit(canonical_json_parser::parse(input)?)?;
        if witness.to_canonical_json() == input {
            Ok(witness)
        } else {
            Err(WitnessDecodeError::NotCanonical)
        }
    }
}

fn admit(value: JsonValue) -> Result<ArchitectureWitness, WitnessDecodeError> {
    let mut members = Members::admit(WitnessObject::Witness, None, value, &WITNESS_MEMBERS)?;
    let format = members.string("format")?;
    if format != WITNESS_FORMAT {
        return Err(WitnessDecodeError::UnsupportedFormat { observed: format });
    }
    let version = members.string("format_version")?;
    if version != WITNESS_FORMAT_VERSION {
        return Err(WitnessDecodeError::UnsupportedVersion { observed: version });
    }
    let checked_commit = checked_commit(members.take("checked_commit")?)?;
    let checker_version = members.string("checker_version")?;
    let policy = policy_claim(&mut members)?;
    let findings = WitnessFindings {
        violations: ascending(
            WitnessField::Violations,
            items(members.array("violations")?, violation)?,
        )?,
        exceptions_used: ascending(
            WitnessField::ExceptionsUsed,
            items(members.array("exceptions_used")?, exception)?,
        )?,
        known_limitations: ascending(
            WitnessField::KnownLimitations,
            items(members.array("known_limitations")?, limitation)?,
        )?,
    };
    Ok(ArchitectureWitness::admit(
        checked_commit,
        &checker_version,
        policy,
        findings,
    )?)
}

fn policy_claim(members: &mut Members) -> Result<PolicyClaim, WitnessDecodeError> {
    let modules = items(members.array("governed_modules")?, |item| match item {
        JsonValue::String(module) => Ok(policy_claim::governed_module(&module)?),
        _ => Err(WitnessDecodeError::WrongKind {
            object: WitnessObject::Witness,
            member: Some("governed_modules"),
            expected: JsonKind::String,
        }),
    })?;
    let observed = members.unsigned("rule_version")?;
    let rule_version =
        u32::try_from(observed).map_err(|_| WitnessDecodeError::RuleVersionExceedsMaximum {
            maximum: u32::MAX,
            observed,
        })?;
    Ok(PolicyClaim::admit(
        &members.string("mechanism")?,
        rule_version,
        ascending(WitnessField::GovernedModules, modules)?,
        PolicyDigest::from_hex(&members.string("policy_digest")?)?,
    )?)
}

fn checked_commit(value: JsonValue) -> Result<CheckedCommit, WitnessDecodeError> {
    let object = WitnessObject::CheckedCommit;
    let mut members = Members::admit(object, Some("checked_commit"), value, &COMMIT_MEMBERS)?;
    let commit = members.string("commit")?;
    let tree = members.word("tree", &TreeState::WORDS)?;
    Ok(CheckedCommit::new(&commit, tree)?)
}

fn violation(value: JsonValue) -> Result<Violation, WitnessDecodeError> {
    let mut members = Members::admit(WitnessObject::Violation, None, value, &VIOLATION_MEMBERS)?;
    Ok(Violation::new(
        &members.string("file")?,
        &members.string("name")?,
    )?)
}

fn exception(value: JsonValue) -> Result<ExceptionEntry, WitnessDecodeError> {
    let mut members = Members::admit(WitnessObject::Exception, None, value, &EXCEPTION_MEMBERS)?;
    Ok(ExceptionEntry::new(
        &members.string("file")?,
        &members.string("name")?,
        &members.string("owner")?,
        &members.string("retirement_issue")?,
        &members.string("approving_adr")?,
    )?)
}

fn limitation(value: JsonValue) -> Result<KnownLimitation, WitnessDecodeError> {
    let object = WitnessObject::Limitation;
    let mut members = Members::admit(object, None, value, &LIMITATION_MEMBERS)?;
    let corpus = members.string("corpus")?;
    let fixture = members.string("fixture")?;
    let kind = members.word("kind", &LimitationKind::WORDS)?;
    Ok(KnownLimitation::new(&corpus, &fixture, kind)?)
}

fn items<Item>(
    values: Vec<JsonValue>,
    admit_item: impl Fn(JsonValue) -> Result<Item, WitnessDecodeError>,
) -> Result<Vec<Item>, WitnessDecodeError> {
    values.into_iter().map(admit_item).collect()
}

/// Requires items in strictly ascending order, which also forbids repeats.
fn ascending<Item: Ord>(
    field: WitnessField,
    items: Vec<Item>,
) -> Result<BTreeSet<Item>, WitnessDecodeError> {
    let misplaced = items
        .windows(2)
        .position(|pair| matches!(pair, [before, after] if before >= after));
    if let Some(position) = misplaced {
        return Err(WitnessDecodeError::NotAscending {
            field,
            index: position.saturating_add(1),
        });
    }
    Ok(items.into_iter().collect())
}

/// The members of one object, held to exactly the names its kind defines.
struct Members {
    object: WitnessObject,
    values: BTreeMap<String, JsonValue>,
}

impl Members {
    /// Admits an object with every name in `defined` and no other. `member`
    /// names the object in its parent for a refusal of its kind.
    fn admit(
        object: WitnessObject,
        member: Option<&'static str>,
        value: JsonValue,
        defined: &[&'static str],
    ) -> Result<Self, WitnessDecodeError> {
        let JsonValue::Object(members) = value else {
            return Err(WitnessDecodeError::WrongKind {
                object,
                member,
                expected: JsonKind::Object,
            });
        };
        if let Some((name, _)) = members
            .iter()
            .find(|(name, _)| !defined.contains(&name.as_str()))
        {
            let name = name.clone();
            return Err(WitnessDecodeError::UnknownMember { object, name });
        }
        let values = members.into_iter().collect::<BTreeMap<_, _>>();
        if let Some(name) = defined.iter().find(|name| !values.contains_key(**name)) {
            return Err(WitnessDecodeError::MissingMember { object, name });
        }
        Ok(Self { object, values })
    }

    fn take(&mut self, name: &'static str) -> Result<JsonValue, WitnessDecodeError> {
        let object = self.object;
        self.values
            .remove(name)
            .ok_or(WitnessDecodeError::MissingMember { object, name })
    }

    const fn wrong_kind(&self, member: &'static str, expected: JsonKind) -> WitnessDecodeError {
        WitnessDecodeError::WrongKind {
            object: self.object,
            member: Some(member),
            expected,
        }
    }

    fn string(&mut self, name: &'static str) -> Result<String, WitnessDecodeError> {
        match self.take(name)? {
            JsonValue::String(text) => Ok(text),
            _ => Err(self.wrong_kind(name, JsonKind::String)),
        }
    }

    fn unsigned(&mut self, name: &'static str) -> Result<u64, WitnessDecodeError> {
        match self.take(name)? {
            JsonValue::Unsigned(value) => Ok(value),
            _ => Err(self.wrong_kind(name, JsonKind::Unsigned)),
        }
    }

    fn array(&mut self, name: &'static str) -> Result<Vec<JsonValue>, WitnessDecodeError> {
        match self.take(name)? {
            JsonValue::Array(items) => Ok(items),
            _ => Err(self.wrong_kind(name, JsonKind::Array)),
        }
    }

    /// Reads a member whose value is one word of a closed vocabulary.
    fn word<Word: Copy>(
        &mut self,
        name: &'static str,
        words: &[(Word, &'static str)],
    ) -> Result<Word, WitnessDecodeError> {
        let observed = self.string(name)?;
        words
            .iter()
            .find(|(_, word)| *word == observed)
            .map(|(value, _)| *value)
            .ok_or(WitnessDecodeError::UnknownWord {
                object: self.object,
                member: name,
                observed,
            })
    }
}
