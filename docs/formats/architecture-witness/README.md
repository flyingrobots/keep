# Keep Architecture Witness Version 1

The Keep Architecture Witness is a record of one run of the import-direction
check. It states which commit was checked, which policy the check was held
to, which mechanism held it, and what that mechanism found.

- Record: `keep.architecture.witness`, version `1.0.0`.
- Canonical JSON profile: `keep.architecture.witness.json/v1`.
- Policy digest domain: `keep.architecture.policy/v1`.
- Implementation: `xtask/src/architecture_witness.rs` and the modules under
  `xtask/src/architecture_witness/`.
- Golden corpus:
  [`conformance/architecture-witness/v1`](../../../conformance/architecture-witness/v1/README.md).
- Decision record: [rationale](rationale.md).

This page defines the record. Nothing emits it yet:
`cargo xtask source-structure-check` prints what it printed before and exits
as it did before. Emitting a witness from the check is issue
[#283](https://github.com/flyingrobots/keep/issues/283).

## What a witness claims

A witness exists only for a check that ran to a verdict. It claims that the
named mechanism, at the named rule version, read the sources of the named
commit under the policy with the named digest, and reported exactly the
listed violations after admitting exactly the listed exceptions.

A witness does not claim that the architecture is sound. Its
`known_limitations` member lists programs the mechanism is known to judge
wrongly, and an empty `violations` array means only that this mechanism
found none.

A check that refuses its input, for example because a source cannot be
classified, has no witness in this version.

The record covers the import-direction law only. It has no member for the
filename policy, the Python refusal or the line-size limits, and it is not
signed or attested.

## Members

The witness is one JSON object with exactly these eleven members. A decoder
refuses any other member and refuses the absence of any of these.

| Member | Kind | Meaning |
| --- | --- | --- |
| `checked_commit` | object | The commit the check ran against, and whether the tree matched it |
| `checker_version` | string | The version of the program that ran the check |
| `exceptions_used` | array of objects | Register entries that admitted a name the check observed |
| `format` | string | Always `keep.architecture.witness` |
| `format_version` | string | Always `1.0.0` |
| `governed_modules` | array of strings | The top-level modules held to the law |
| `known_limitations` | array of objects | Recorded programs the mechanism judges wrongly |
| `mechanism` | string | The identifier of the mechanism that held the policy |
| `policy_digest` | string | The digest of the policy, as 64 lowercase hexadecimal digits |
| `rule_version` | integer | The version of the mechanism's rules, `0` to `4294967295` |
| `violations` | array of objects | Adapter-owned names governed files name with no exception |

### `checked_commit`

| Member | Kind | Meaning |
| --- | --- | --- |
| `commit` | string | The full commit name: 40 or 64 lowercase hexadecimal digits |
| `tree` | string | `clean` or `modified` |

`clean` means the checked sources were exactly the commit's. `modified` means
they differed: the commit then names the base of what was checked, and no
commit names what was checked. A consumer that needs a verdict about a commit
must refuse a `modified` witness.

### `violations` items

| Member | Kind | Meaning |
| --- | --- | --- |
| `file` | string | Repository-relative path of the importing file |
| `name` | string | The adapter-owned name as the file writes it; `*` for a glob that reaches names the mechanism cannot list |

A violation carries no line number, because the resolver reports a file and
a name and nothing else. The [rationale](rationale.md#violations-carry-no-line)
says how a later version adds one.

### `exceptions_used` items

| Member | Kind | Meaning |
| --- | --- | --- |
| `file` | string | Repository-relative path of the importing file |
| `name` | string | The adapter-owned name as the file writes it |
| `owner` | string | The issue that retires the exception |

### `known_limitations` items

| Member | Kind | Meaning |
| --- | --- | --- |
| `corpus` | string | The coordinate of the corpus that records the program, for example `keep.architecture-zoo/v1` |
| `fixture` | string | The fixture's name in that corpus |
| `kind` | string | `cannot-enforce` or `falsely-reports` |

`cannot-enforce` is a violation the mechanism passes in silence.
`falsely-reports` is a lawful program the mechanism reports. The words are
those of the [architecture zoo](../../../conformance/architecture-zoo/v1/README.md#outcome).
For the resolver the zoo records 17 of the first kind and 5 of the second.

### Field bounds

| Field | Bound |
| --- | --- |
| Every string | Not empty; no character from U+0000 to U+001F and no U+007F |
| `file` | At most 1,024 bytes; a path under `keep.golden-file-worldline.path/v1` (relative, `/`-separated, no empty, `.` or `..` segment, no backslash, colon or NUL) |
| `name`, `owner`, `corpus`, `fixture`, `mechanism`, `checker_version` | At most 255 bytes |
| `governed_modules` items | At most 255 bytes; an ASCII Rust identifier, `[A-Za-z_][A-Za-z0-9_]*` |
| `governed_modules` | At least one item |
| The whole record | At most 61,440 bytes |

Strings are sequences of Unicode scalar values. Nothing is normalized: two
paths that differ only in normalization form are two paths.

### Array order

Every array is in strictly ascending order, so it is sorted and has no
repeated item. Items compare field by field as UTF-8 bytes:

- `governed_modules` by the module name;
- `violations` by `file`, then `name`;
- `exceptions_used` by `file`, then `name`, then `owner`;
- `known_limitations` by `corpus`, then `fixture`, then `kind`.

A decoder refuses an array that is not in this order. The order never comes
from a filesystem or a hash map.

### Size bound

A witness whose canonical encoding exceeds 61,440 bytes is refused at
construction with `WitnessError::EncodedTooLarge`, and a decoder refuses
longer input before it parses anything. The bound is 65,536 bytes, where a
Parley-vous record may move to a sidecar file, less 4,096 bytes reserved for
that protocol's line envelope. A check that finds more than fits has no
witness in this version; carrying a larger record in a sidecar is a decision
for the emitter (#283).

The clean witness for `main` is 2,759 bytes.

## Canonical JSON profile `keep.architecture.witness.json/v1`

One witness has exactly one encoding. The profile is scoped to this record;
it is not Keep's general canonical JSON profile, which does not exist yet.

- **Encoding.** UTF-8 with no byte order mark.
- **Values.** Objects, arrays, strings and unsigned integers. There are no
  floating-point numbers, no negative numbers, no `true`, `false` or `null`.
- **Whitespace.** None, anywhere. The record does not end with a newline.
- **Member order.** Members are in ascending order of their names compared as
  sequences of UTF-16 code units, the property ordering of RFC 8785 section
  3.2.3. Every member name in version `1.0.0` is ASCII, where that order is
  byte order.
- **Duplicate members.** Refused.
- **Integers.** Shortest decimal form: `0`, or a digit from `1` to `9`
  followed by digits. No sign, fraction, exponent or leading zero. The
  largest admitted integer is 9,007,199,254,740,991, which is 2^53 - 1.
- **Strings.** `"` is written `\"` and `\` is written `\\`. U+0008, U+0009,
  U+000A, U+000C and U+000D are written `\b`, `\t`, `\n`, `\f` and `\r`. Every
  other character below U+0020 is written `\u00` followed by two lowercase
  hexadecimal digits. Every other character, U+007F and all non-ASCII
  characters included, is written as itself in UTF-8. No other escape is
  admitted: not `\/`, not `\u` for a character that has another form, not
  uppercase hexadecimal, not a surrogate escape. This is the rule of RFC 8785
  section 3.2.2.2.
- **Array order.** Kept as given by the profile; the record's own rules above
  fix it.
- **Nesting.** At most three containers deep, which is the depth of the
  record.
- **Trailing bytes.** Refused.

For the values the profile admits, its bytes are the bytes RFC 8785 (JCS)
produces. The profile is narrower than RFC 8785: it has no number
serialization rule beyond unsigned integers, and a decoder under it refuses
noncanonical input where RFC 8785 only defines output.

## Decoding

`ArchitectureWitness::decode` parses, validates, then admits:

1. It refuses input longer than 61,440 bytes.
2. It parses the bytes under the profile. The parser is hand-written, does
   not use `serde_json`, and refuses each noncanonical spelling with its own
   typed error and byte offset (`CanonicalJsonError`).
3. It holds each object to exactly its members, each member to its kind, each
   vocabulary to its words, and each array to its order
   (`WitnessDecodeError`).
4. It builds the witness through the same checked constructors a caller uses
   (`WitnessError`).
5. It re-encodes the admitted witness and requires the bytes to equal the
   input (`WitnessDecodeError::NotCanonical`). No input is known to reach
   this refusal; it is the final guard if a spelling was missed above.

A decoded `policy_digest` is a claim. The decoder checks its form, not that
it is the digest of any policy. To verify it, build the policy and compare
digests.

## Policy digest

The policy is everything that decides the verdict other than the source
being checked. The digest is BLAKE3-256 over the preimage below. The witness
JSON is never hashed.

### Preimage

Integers are little-endian. `text` is a `u32` byte length followed by that
many UTF-8 bytes. Lists are a `u32` count followed by the items in strictly
ascending UTF-8 byte order.

| Order | Field | Encoding | Value on `main` |
| --- | --- | --- | --- |
| 1 | Domain | The 27 bytes `keep.architecture.policy/v1`, then one `0x00` byte | |
| 2 | Mechanism identifier | `text` | `keep.import-direction.resolver` |
| 3 | Rule version | `u32` | `1` |
| 4 | Source prefix | `text` | `src/` |
| 5 | Adapter module | `text` | `adapters` |
| 6 | Governed modules | list of `text` | `authenticated_read`, `pipeline`, `store` |
| 7 | Exception ceiling | `u32` | `0` |
| 8 | Exception register | list of entries, each `text` file, `text` name, `text` owner, ordered by file, name, owner | empty |
| 9 | Source byte bound | `u64` | `1048576` |
| 10 | Module load bound | `u64` | `2000` |
| 11 | Resolution depth bound | `u64` | `16` |
| 12 | Resolution lookup bound | `u64` | `1000` |
| 13 | Expanded segment bound | `u64` | `4096` |

The preimage for `main` is 181 bytes and its digest is
`e7299037293952c5857803314d08d89f0a64a6964da1e3dadabd13ca5737f0c6`.

### What is in the policy and what is not

In, because changing it can change the verdict on unchanged source:

- the mechanism and its rule version;
- the boundary: the source prefix and the adapter module's name;
- the governed modules;
- the exception register, entry by entry, and its ceiling;
- the five bounds that turn a pass into a refusal.

Out:

- **The checked commit.** It is a separate member, so two commits checked
  under the same rules share a digest.
- **The checker version.** It is a separate member. A rule change that alters
  what the mechanism reports raises the rule version, which is in the policy;
  a release that changes nothing about the rules does not move the digest.
- **Known limitations.** They describe the mechanism's reach and do not
  decide a verdict.
- **The adapter name set of the name-set law.** That mechanism does not exist
  on `main`. It takes a mechanism identifier of its own, and the preimage for
  that identifier adds the name set.
- **The order in which a caller lists governed modules.** The preimage sorts
  them.

A policy input left out of the preimage would make two different rule sets
look identical. The law `changing_any_one_policy_input_changes_the_digest`
enumerates the inputs and destructures the policy without a rest pattern, so
a new input does not compile until it has a mutation there.

### Mechanism identifiers

| Identifier | Rule version | Mechanism |
| --- | --- | --- |
| `keep.import-direction.resolver` | `1` | The resolver under `xtask/src/source_structure/import_direction/` |

No production code names the identifier or the rule version yet; the law
that binds the committed digest to the resolver's constants states them
(`xtask/src/source_structure/import_direction/tests/witness_policy.rs`).

## Carrying a witness on Parley-vous

The record is shaped to ride the Parley-vous protocol (specification v0.3)
without redesign. Keep does not depend on Parley-vous and does not speak the
protocol yet; that is issues
[#277](https://github.com/flyingrobots/keep/issues/277) and
[#278](https://github.com/flyingrobots/keep/issues/278). The assumptions made
from the specification are:

- A tool's result is one line whose `value` member holds the tool's record
  and whose `_schema` member holds the record's identifier and version. The
  witness is that `value`.
- A command declares the records it emits by `{ "id", "version" }` under
  `emits` and publishes each schema in a `schema` line.
  [`keep.architecture.witness.schema.json`](keep.architecture.witness.schema.json)
  is that schema document: it describes the whole result line.
- A record whose UTF-8 serialization exceeds 65,536 bytes may move to a
  sidecar. The witness bound keeps every witness on one line.
- Every integer field has a maximum of 9,007,199,254,740,991. The profile has
  the same maximum.
- No witness member, at any depth, is named `event`, `t`, `seq`, `run`,
  `value`, `_schema`, `inv`, `session`, `tool` or `v`.

Only the bytes of the `value` are canonical. The line around them belongs to
Parley-vous, which fixes no canonical JSON for a line.

The schema is open, as Parley-vous schemas are: it does not set
`additionalProperties`. The Keep decoder is closed and admits exactly version
`1.0.0`.

### The check that the golden witnesses are valid

No JSON Schema validator runs in this repository, so nothing validates the
golden witnesses against the schema file. The named check is the decoder:

- `the_clean_fixture_decodes_to_its_typed_value`,
  `the_violation_fixture_decodes_to_its_typed_value` and
  `the_exception_fixture_decodes_to_its_typed_value` admit each golden
  witness;
- the laws in `xtask/src/architecture_witness/tests/schema_agreement.rs` hold
  the schema file to the decoder: each object declares and requires exactly
  the members the decoder admits, and the schema pins the same record name,
  version, vocabularies and rule-version maximum.

Those laws compare names and vocabularies. They do not check the schema's
`pattern`, `minLength` or `maxLength` keywords against the decoder's bounds.

## Evidence

Run the laws with:

```bash
cargo test -p xtask --locked --lib architecture_witness
cargo test -p xtask --locked --test architecture_witness_fuzz
cargo test -p xtask --locked --bin xtask witness_policy
```

| Claim | Law |
| --- | --- |
| Each golden witness re-encodes from its typed value to the committed bytes | `the_clean_witness_encodes_to_its_committed_bytes` and the two beside it |
| The policy preimage is the committed bytes | `the_main_policy_preimage_is_the_committed_bytes` |
| The policy digest is the committed golden value | `the_main_policy_digest_is_the_committed_golden_value` |
| The digest is the digest of the constants the resolver runs with | `the_policy_the_resolver_runs_with_has_the_committed_digest` |
| Changing any one policy input changes the digest | `changing_any_one_policy_input_changes_the_digest` |
| Each noncanonical spelling is refused by name | the laws in `tests/canonical_json_refusals.rs` |
| Each single-field mutation of a golden witness is refused by name | the laws in `tests/corruption.rs` |
| Encode, decode, encode is stable | `every_generated_witness_survives_encode_decode_encode_unchanged` |
| No single-byte change is admitted as a second spelling | `no_single_byte_change_to_a_fixture_is_admitted_as_another_spelling` |
| The size bound is exact | `a_witness_exactly_at_the_size_bound_is_admitted_and_decodes` and `a_witness_one_byte_over_the_size_bound_is_refused_at_construction` |

The decoder has a fuzz target, `fuzz/fuzz_targets/architecture_witness.rs`,
seeded with the three golden witnesses.

### What is not shown

- That the digest ignores a change to checked source is true by
  construction: no function that builds a policy takes source. No law changes
  a source file and compares digests, because nothing reads source into a
  witness yet.
- `WitnessDecodeError::NotCanonical` has no law that reaches it.
- No law checks that `exceptions_used` is a subset of the policy's register
  or that the violations and exceptions are disjoint. The emitter (#283) owes
  both.
- The generated law uses four fixed seeds and 256 cases. It does not run with
  a random seed.
- No fuzz campaign has run against the target outside hosted CI.
