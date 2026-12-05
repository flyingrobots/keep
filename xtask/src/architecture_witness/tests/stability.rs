//! Stability laws: encoding and decoding are inverse on every admitted
//! witness, and no admitted input has a second spelling.

use std::collections::BTreeSet;
use std::error::Error;

use super::super::{
    ArchitecturePolicy, ArchitectureWitness, CheckedCommit, ExceptionEntry, KnownLimitation,
    LimitationKind, PolicyParts, TreeState, Violation, WitnessFindings,
};
use super::mutation::replaced;
use super::{CLEAN, EXCEPTION, Law, VIOLATION, main_parts};

/// The fixed seeds of the generated law. A failure names its seed and case;
/// replay with `cargo test -p xtask --lib architecture_witness::tests::stability`.
const SEEDS: [u64; 4] = [0, 1, 0x9e37_79b9_7f4a_7c15, u64::MAX];
const CASES_PER_SEED: usize = 64;
/// Characters a name may hold: ASCII, both escaped characters, a two-byte,
/// a three-byte and a four-byte character, and one above U+E000 that sorts
/// differently in UTF-8 and UTF-16.
const NAME_ALPHABET: [char; 12] = [
    'a',
    'Z',
    '_',
    '*',
    ' ',
    '"',
    '\\',
    '/',
    '\u{e9}',
    '\u{6f22}',
    '\u{1f600}',
    '\u{ff5e}',
];
/// Characters a path segment may hold.
const SEGMENT_ALPHABET: [char; 8] = [
    'a',
    'b',
    '-',
    '"',
    '\u{e9}',
    '\u{6f22}',
    '\u{1f600}',
    '\u{ff5e}',
];
const HEX_ALPHABET: [char; 16] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f',
];
const GOVERNED: [&[&str]; 4] = [
    &["store"],
    &["a", "Z9"],
    &["_x", "authenticated_read", "pipeline"],
    &["authenticated_read", "pipeline", "store"],
];

/// `SplitMix64`, the generator the repository's corpora already use.
struct Generator(u64);

impl Generator {
    const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// A value below `bound`, or zero when `bound` is zero.
    fn below(&mut self, bound: usize) -> usize {
        u64::try_from(bound)
            .ok()
            .and_then(|bound| self.next().checked_rem(bound))
            .and_then(|value| usize::try_from(value).ok())
            .unwrap_or(0)
    }

    fn pick<Item: Copy>(&mut self, items: &[Item]) -> Result<Item, &'static str> {
        items
            .get(self.below(items.len()))
            .copied()
            .ok_or("nothing to pick from")
    }

    /// Text of one to `longest` characters from `alphabet`.
    fn text(&mut self, alphabet: &[char], longest: usize) -> Result<String, &'static str> {
        let mut text = String::from(self.pick(alphabet)?);
        for _ in 0..self.below(longest) {
            text.push(self.pick(alphabet)?);
        }
        Ok(text)
    }

    fn name(&mut self) -> Result<String, &'static str> {
        self.text(&NAME_ALPHABET, 6)
    }

    fn path(&mut self) -> Result<String, &'static str> {
        let mut path = self.text(&SEGMENT_ALPHABET, 6)?;
        for _ in 0..self.below(3) {
            path.push('/');
            path.push_str(&self.text(&SEGMENT_ALPHABET, 6)?);
        }
        Ok(path)
    }

    fn commit(&mut self) -> Result<CheckedCommit, Box<dyn Error>> {
        let tree = self.pick(&[TreeState::Clean, TreeState::Modified])?;
        let mut name = String::new();
        for _ in 0..self.pick(&[40, 64])? {
            name.push(self.pick(&HEX_ALPHABET)?);
        }
        Ok(CheckedCommit::new(&name, tree)?)
    }

    fn findings(&mut self) -> Result<WitnessFindings, Box<dyn Error>> {
        let mut findings = WitnessFindings::default();
        for _ in 0..self.below(4) {
            let violation = Violation::new(&self.path()?, &self.name()?)?;
            findings.violations.insert(violation);
        }
        // Each entry's file starts with its index, so no two share a scope.
        for index in 0..self.below(3) {
            let entry = ExceptionEntry::new(
                &format!("e{index}/{}", self.path()?),
                &self.name()?,
                &self.name()?,
                &self.name()?,
                &self.path()?,
            )?;
            findings.exceptions_used.insert(entry);
        }
        for _ in 0..self.below(3) {
            let kind = self.pick(&[
                LimitationKind::CannotEnforce,
                LimitationKind::FalselyReports,
            ])?;
            let limitation = KnownLimitation::new(&self.name()?, &self.name()?, kind)?;
            findings.known_limitations.insert(limitation);
        }
        Ok(findings)
    }

    fn witness(&mut self) -> Result<ArchitectureWitness, Box<dyn Error>> {
        let findings = self.findings()?;
        let policy = ArchitecturePolicy::new(PolicyParts {
            governed_modules: self.pick(&GOVERNED)?,
            rule_version: u32::try_from(self.next() >> 32)?,
            exceptions: findings.exceptions_used.clone(),
            exception_ceiling: u32::try_from(findings.exceptions_used.len())?,
            ..main_parts()
        })?;
        Ok(ArchitectureWitness::new(
            self.commit()?,
            &self.name()?,
            &policy,
            findings,
        )?)
    }
}

/// The classes a witness belongs to, so the corpus cannot be all one kind.
fn classes_of(witness: &ArchitectureWitness, bytes: &[u8]) -> Vec<&'static str> {
    let findings = witness.findings();
    let empty = findings.violations.is_empty()
        && findings.exceptions_used.is_empty()
        && findings.known_limitations.is_empty();
    [
        (bytes.contains(&b'\\'), "escaped"),
        (!bytes.is_ascii(), "non-ascii"),
        (!findings.violations.is_empty(), "violations"),
        (!findings.exceptions_used.is_empty(), "exceptions"),
        (!findings.known_limitations.is_empty(), "limitations"),
        (
            witness.checked_commit().tree() == TreeState::Modified,
            "modified",
        ),
        (empty, "no findings"),
    ]
    .into_iter()
    .filter_map(|(belongs, class)| belongs.then_some(class))
    .collect()
}

#[test]
fn every_generated_witness_survives_encode_decode_encode_unchanged() -> Law {
    let mut classes = BTreeSet::new();
    let mut checked = Vec::new();
    for seed in SEEDS {
        let mut generator = Generator(seed);
        for case in 0..CASES_PER_SEED {
            let witness = generator.witness()?;
            let bytes = witness.to_canonical_json();
            let decoded = ArchitectureWitness::decode(&bytes);
            assert_eq!(
                decoded.as_ref(),
                Ok(&witness),
                "seed {seed:#x}, case {case}"
            );
            assert_eq!(
                decoded?.to_canonical_json(),
                bytes,
                "seed {seed:#x}, case {case}"
            );
            classes.extend(classes_of(&witness, &bytes));
            checked.push((seed, case));
        }
    }
    assert_eq!(checked.len(), 256, "generated witnesses checked");
    assert_eq!(
        classes.into_iter().collect::<Vec<_>>(),
        [
            "escaped",
            "exceptions",
            "limitations",
            "modified",
            "no findings",
            "non-ascii",
            "violations"
        ],
        "every class of witness was generated"
    );
    Ok(())
}

/// Replaces each byte of each fixture, in turn, with each of five bytes.
/// Every result is refused or is itself canonical: it re-encodes to exactly
/// the mutated input. No mutation is admitted as a second spelling.
#[test]
fn no_single_byte_change_to_a_fixture_is_admitted_as_another_spelling() -> Law {
    let (mut refused, mut admitted) = (Vec::new(), Vec::new());
    for fixture in [CLEAN, VIOLATION, EXCEPTION] {
        for (offset, original) in fixture.iter().enumerate() {
            for replacement in [b' ', b'"', b'0', b'}', 0xff] {
                if *original == replacement {
                    continue;
                }
                let mutated = replaced(fixture, offset, 1, &[replacement])?;
                match ArchitectureWitness::decode(&mutated) {
                    Ok(witness) => {
                        assert_eq!(witness.to_canonical_json(), mutated, "offset {offset}");
                        admitted.push(offset);
                    }
                    Err(_) => refused.push(offset),
                }
            }
        }
    }
    assert!(!refused.is_empty(), "no mutation was refused");
    assert!(
        !admitted.is_empty(),
        "no mutation was admitted as a distinct record"
    );
    Ok(())
}
