# Architecture Witness Corpus v1

This directory is the golden corpus for the record
`keep.architecture.witness`, version `1.0.0`. It freezes the canonical bytes
of four witnesses and the preimage and digest of the two policies they were
held to, independently of the encoder that must reproduce them.

The normative format is the
[Keep Architecture Witness specification](../../../docs/formats/architecture-witness/README.md).
Issue [#282](https://github.com/flyingrobots/keep/issues/282) defines the
record. Nothing emits a witness yet; that is issue
[#283](https://github.com/flyingrobots/keep/issues/283).

## Files

- `clean.witness.json` is a check of a clean tree that found no violation and
  used no exception.
- `violation.witness.json` is a check of a modified tree that found two
  violations: a glob the resolver could not list, named `*`, and a name in a
  file whose path holds a non-ASCII character.
- `exception.witness.json` is a check under a policy whose register holds one
  entry, which the check used.
- `escaped.witness.json` pins the string rule and the array-order rule. Its
  checker version and one violation name need `\"` and `\\`; one path holds
  U+00EF; and two violations in one file are named U+FF5E and U+1F600, which
  sort in that order as UTF-8 bytes and in the other order as UTF-16 code
  units. It carries no limitations.
- `main-policy.preimage.hex` and `main-policy.digest` are the preimage and
  BLAKE3 digest of the policy on `main`: three governed modules, an empty
  register and a ceiling of zero. The clean, violation and escaped witnesses
  carry this digest.
- `exception-policy.preimage.hex` and `exception-policy.digest` are the same
  policy with one register entry and a ceiling of one. The exception witness
  carries this digest.
- `schema/` holds Parley-vous result lines for JSON Schema validation, described under [Schema-validation fixtures](#schema-validation-fixtures).
- `ORIGIN.md` records how each file was built.

A `*.witness.json` file holds exactly the canonical bytes of one witness
under the profile `keep.architecture.witness.json/v1`: one line with no
whitespace and no final newline. Adding a newline makes the file a different,
refused input.

A `*.preimage.hex` file holds the preimage as lowercase hexadecimal followed
by one LF. Hexadecimal is fixture transport; the decoded bytes are the
preimage. A `*.digest` file holds 64 lowercase hexadecimal digits followed by
one LF.

| Policy | Preimage bytes | Digest |
| --- | --- | --- |
| `main-policy` | 211 | `95bc7e866cf89b8ead3a9828893b913d454ff8f6b205c37a144cea80b154d4ec` |
| `exception-policy` | 359 | `e3826e43149adf6450fa4a0d1770c97d216d687531c219021a280c416148da24` |

## What the witnesses share

Each witness names commit `99f8084eda4512cf0bcab6a95faffc339dd5cfe2`,
mechanism `keep.import-direction.resolver` at rule version `1`, and the
governed modules `authenticated_read`, `pipeline` and `store`. All but the
escaped witness name checker version `0.0.0`.

The clean, violation and exception witnesses carry the resolver's 22 known
limitations from the
[architecture zoo](../../architecture-zoo/v1/README.md): the 17 fixtures whose
truth is `violation` and whose resolver outcome is `cannot-enforce`, and the
5 whose truth is `lawful` and whose outcome is `falsely-reports`.

The exception entry is file `src/store/reference_port_tests.rs`, name
`ReferenceStore`, owner `flyingrobots`, retirement issue
`flyingrobots/keep#255` and decision record
`docs/adr/0004-hexagonal-boundary-architecture.md`. It is in no register: the
register on `main` is empty, and that decision record does not name this file
and name, so the register's own law would refuse the entry. The fixture
needs values of the right shape for the record's members, and the witness
format bounds those members without applying the register's law.

## What the witnesses do not show

No golden witness contains a control-character escape (`\b`, `\t`, `\n`,
`\f`, `\r` or `\u00xx`), because no field admits a control character. Those
escapes are checked by one law over a bare string, not by a fixture.

## Schema-validation fixtures

The schema [`keep.architecture.witness.schema.json`](../../../docs/formats/architecture-witness/keep.architecture.witness.schema.json) describes a whole Parley-vous result line with the witness as its `value`, so a bare witness is not valid against it. The files under `schema/` are result lines: a fixed prefix (`_schema`, `event` `result`, `run`, `seq`, `t`), a witness as `value`, and `}`. `cargo xtask documentation-integrity-check` validates them with `ajv` 8.20.0, JSON Schema Draft 2020-12 in strict mode, through the adapter `scripts/documentation-tools/keep-witness-schema.mjs`, and the laws in `xtask/src/architecture_witness/tests/schema_fixtures.rs` decode each `value`.

| Fixture | Schema | Decoder |
| --- | --- | --- |
| `accepted/clean`, `accepted/violation`, `accepted/exception`, `accepted/escaped` | accepts | admits; the `value` is the golden witness byte for byte |
| `rejected/uppercase-policy-digest` | rejects (`pattern`) | refuses: `TextRefusal::NotLowerHex` |
| `rejected/empty-governed-modules` | rejects (`minItems`) | refuses: `WitnessError::GovernedModulesEmpty` |
| `rejected/rule-version-over-u32` | rejects (`maximum`) | refuses: `RuleVersionExceedsMaximum` |
| `rejected/unknown-tree-state` | rejects (`enum`) | refuses: `UnknownWord` |
| the four bare `*.witness.json` files | rejects (no `event`, `value` and other line members) | admits; they are the golden witnesses |
| `differences/multibyte-over-byte-bound` | accepts: 128 characters are within `maxLength` 255 | refuses: 256 bytes, `TextRefusal::TooLong` |
| `differences/unsorted-violations` | accepts: the schema states no array order | refuses: `NotAscending` |
| `differences/unknown-member` | accepts: the schema is open | refuses: `UnknownMember` |
| `differences/c1-control-character` | accepts: the schema states no control-character rule | refuses: `TextRefusal::ControlCharacter` (U+0085) |
| `differences/parent-segment-path` | accepts: the schema states no path profile | refuses: `RelativePathError::ParentSegment` |
| `differences/duplicate-member` | accepts: a validator sees parsed values | refuses: `CanonicalJsonError::MemberDuplicated` |
| `differences/noncanonical-whitespace` | accepts: a validator sees parsed values | refuses: `CanonicalJsonError::Whitespace` |

Every file is named `<fixture>.result.json`. A fixture under `differences/` is an intentional difference between schema validation and canonical decoder admission; the decoder governs.

## Laws that read this corpus

The laws are in `xtask/src/architecture_witness/tests/`. Run them with:

```bash
cargo test -p xtask --locked --lib architecture_witness
```

- Each witness is rebuilt from a typed value written out in the test, and
  the encoder must produce the committed bytes.
- Each witness must decode to that typed value.
- The policy preimage and digest must equal the committed bytes, and the
  resolver's own constants must produce the committed digest.
- The limitations in the clean witness must be exactly the 22 the zoo
  manifest records.
- Each mutation of a witness must be refused with a stated typed error. The
  mutations are tables in `canonical_json_refusals.rs`,
  `member_corruption.rs` and `finding_corruption.rs`, not files here: each is
  a find-and-replace on one of these fixtures.
- Each schema-validation fixture must carry its witness inside the exact line framing, and the decoder must give its `value` the outcome the table above states.

The four witnesses are also the seeds of the `architecture_witness` fuzz
target.

## Changing the corpus

Until the record is emitted, a correction regenerates these files in place;
ORIGIN records each time that happened. After that, a committed file changes
only when the record changes, and a record change is a new version with a
new directory. If a policy input on `main` changes, add the new policy's
preimage and digest and a witness that carries it.
