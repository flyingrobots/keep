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
| `exceptions_used` | array of objects | Entries of the exception register that admitted a name the check observed |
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

An item is one entry of the architectural exception register
(`xtask/src/source_structure/exception_register.rs`), with the register's
fields under the register's names. The register nests `file` and `name` in a
scope; the witness writes them beside the other fields.

| Member | Kind | Meaning |
| --- | --- | --- |
| `approving_adr` | string | Repository-relative path of the decision record that approves the entry |
| `file` | string | Repository-relative path of the one file the entry covers |
| `name` | string | The one adapter-owned name that file may write |
| `owner` | string | The GitHub login of the maintainer who answers for the entry |
| `retirement_issue` | string | The issue that removes the entry, written `owner/repo#N` |

The register's `rationale` field is not carried. The
[rationale](rationale.md#exception-entries-are-the-registers) says why.

The witness bounds each member as the table under
[Field bounds](#field-bounds) states. It does not repeat the register's own
law, which holds `owner` to a login, `retirement_issue` to `owner/repo#N` and
`approving_adr` to a numbered file under `docs/adr/` that names the entry.

An array holds at most one entry for one `file` and `name`. A witness built
from a policy must use only entries of that policy's register, each field
equal; the constructor refuses any other with `ExceptionNotInRegister`. A
decoder cannot check that, because a witness does not carry the register.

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
| Every string | Not empty; no control character, as defined below |
| `file`, `approving_adr` | At most 1,024 bytes; a path under `keep.golden-file-worldline.path/v1` (relative, `/`-separated, no empty, `.` or `..` segment, no backslash, colon or NUL) |
| `name`, `owner`, `retirement_issue`, `corpus`, `fixture`, `mechanism`, `checker_version` | At most 255 bytes |
| `governed_modules` items | At most 255 bytes; an ASCII Rust identifier, `[A-Za-z_][A-Za-z0-9_]*` |
| `governed_modules` | At least one item |
| The whole record | At most 61,440 bytes |

**Control characters.** No string in a witness holds a code point from U+0000
to U+001F or from U+007F to U+009F. That is 65 code points: the C0 controls,
DELETE and the C1 controls. The set is this format's, written out here and
in the code as a list of ranges; it does not follow any library's or any
Unicode version's definition of "control". U+0020, U+007E and U+00A0 are
admitted. A decoder refuses a string holding one of the 65 with
`TextRefusal::ControlCharacter`.

**Lengths are bytes.** Every length bound counts UTF-8 bytes. The schema
file's `maxLength` keywords count characters, as JSON Schema defines them, so
a string of non-ASCII characters can satisfy the schema and exceed the bound.
The decoder governs; the fixture `differences/multibyte-over-byte-bound` shows it (see [Where schema validation and the decoder differ](#where-schema-validation-and-the-decoder-differ)).

Strings are sequences of Unicode scalar values. Nothing is normalized: two
paths that differ only in normalization form are two paths.

### Array order

Every array is in strictly ascending order, so it is sorted and has no
repeated item. Items compare field by field, each field as its UTF-8 bytes:

- `governed_modules` by the module name;
- `violations` by `file`, then `name`;
- `exceptions_used` by `file`, then `name`. One `file` and `name` appear at
  most once, so those two fields decide the order;
- `known_limitations` by `corpus`, then `fixture`, then `kind`.

A decoder refuses an array that is not in this order. The order never comes
from a filesystem or a hash map.

This is a second ordering rule beside the profile's member order, and the
two differ. Member names are ordered by UTF-16 code units; array items by
UTF-8 bytes. They disagree for a character at or above U+E000 in the Basic
Multilingual Plane compared with one outside it: U+FF5E is `EF BD 9E` in
UTF-8 and `FF5E` in UTF-16, U+1F600 is `F0 9F 98 80` and `D83D DE00`, so
U+FF5E sorts first in an array and would sort second as a member name. The
golden witness `escaped.witness.json` holds exactly that pair. The
[rationale](rationale.md#two-ordering-rules) says why there are two rules.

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
- **Strings.** `"` is written `\"` and `\` is written `\\`. Every other
  character a version `1.0.0` witness can hold is written as itself in
  UTF-8, U+00A0 and all other non-ASCII characters included. No other escape
  is admitted: not `\/`, not `\u` for a character that has another form, not
  uppercase hexadecimal, not a surrogate escape.
- **Array order.** The profile keeps the order given; the record's rules
  above fix it.
- **Nesting.** At most three containers deep, which is the depth of the
  record.
- **Trailing bytes.** Refused.

### Control-character escapes cannot occur in `1.0.0`

The profile's full string rule also covers characters below U+0020: U+0008,
U+0009, U+000A, U+000C and U+000D are written `\b`, `\t`, `\n`, `\f` and
`\r`, and every other one is written `\u00` followed by two lowercase
hexadecimal digits. The writer and the parser implement that, and a parser
refuses a control character written raw.

No field of record version `1.0.0` admits a control character, so **no valid
witness contains any of those escapes**, and no golden witness can show one.
A decoder that meets `\n` in a field parses it and then refuses the field.
The arms exist so that the profile's string rule is whole. One private law,
`control_characters_are_written_and_read_by_the_profile_string_rule`, holds
them to bytes written by hand. That is the only evidence for them.

### Relation to RFC 8785

The member order and the string rule are taken from RFC 8785 (JCS), sections
3.2.3 and 3.2.2.2. The profile is narrower: it has no number rule beyond
unsigned integers, and its decoder refuses noncanonical input where RFC 8785
only defines output.

What is checked: the four golden witnesses were written by hand from the
rules above and the encoder reproduces them, and `jq -cjS .` over each
golden witness reproduces its bytes. `jq` sorts members by code point and is
not a JCS implementation; for these ASCII member names the orders agree. No
RFC 8785 implementation runs in this repository, so byte equality with RFC
8785 is the design intent and is not a tested claim.

## Decoding

`ArchitectureWitness::decode` parses, validates, then admits:

1. It refuses input longer than 61,440 bytes.
2. It parses the bytes under the profile. The parser is hand-written, does
   not use `serde_json`, and refuses each noncanonical spelling with its own
   typed error and byte offset (`CanonicalJsonError`).
3. It holds each object to exactly its members, each member to its kind, each
   vocabulary to its words, and each array to its order
   (`WitnessDecodeError`).
4. It builds the witness through the same field constructors a caller uses
   (`WitnessError`).
5. It re-encodes the admitted witness and requires the bytes to equal the
   input (`WitnessDecodeError::NotCanonical`). No input is known to reach
   this refusal; it is the final guard if a spelling was missed above.

A decoded `policy_digest` is a claim. The decoder checks its form, not that
it is the digest of any policy. To verify it, build the policy and compare
digests.

### A decoded claim cannot build a witness

`ArchitectureWitness::new` takes an `ArchitecturePolicy`, which computes its
own digest. It does not take a `PolicyClaim`. A claim read out of a decoded
witness has the same type as a computed one, but no public function builds a
witness from a claim, so bytes from outside cannot be relabelled as a
witness Keep computed. The emitter (#283) must keep it so: it builds every
witness from the policy the check ran with, never from a decoded record.

## Policy digest

The policy is everything that decides the verdict other than the source
being checked. The digest is BLAKE3-256 over the preimage below. The witness
JSON is never hashed.

### Preimage

Integers are **big-endian**, as Keep's other identity preimages are: the
`text` length prefixes, the list counts, the rule version, the ceiling and
the seven bounds. `text` is a `u32` byte length followed by that many UTF-8
bytes. A list is a `u32` count followed by its items in
strictly ascending order.

| Order | Field | Encoding | Value on `main` |
| --- | --- | --- | --- |
| 1 | Domain | The 27 bytes `keep.architecture.policy/v1`, then one `0x00` byte | |
| 2 | Mechanism identifier | `text` | `keep.import-direction.resolver` |
| 3 | Rule version | `u32` | `1` |
| 4 | Source prefix | `text` | `src/` |
| 5 | Crate root file | `text` | `src/lib.rs` |
| 6 | Adapter module | `text` | `adapters` |
| 7 | Governed modules | list of `text`, ascending as UTF-8 bytes | `authenticated_read`, `pipeline`, `store` |
| 8 | Exception ceiling | `u32` | `0` |
| 9 | Exception register | list of entries, ascending by file then name as UTF-8 bytes; each entry is five `text` fields in the order file, name, owner, retirement issue, approving decision record | empty |
| 10 | Source byte bound | `u64` | `1048576` |
| 11 | Module load bound | `u64` | `2000` |
| 12 | Resolution depth bound | `u64` | `16` |
| 13 | Resolution lookup bound | `u64` | `1000` |
| 14 | Expanded segment bound | `u64` | `4096` |
| 15 | Use-tree group depth bound | `u64` | `16` |
| 16 | Inline module depth bound | `u64` | `16` |

Fields 10 to 16 are the limits under which the resolver refuses its input instead of reaching a verdict, each the constant it runs with: `SOURCE_BYTE_LIMIT` (`import_direction.rs`), `MODULE_LOAD_BUDGET` (`crate_modules.rs`), `RESOLUTION_DEPTH_LIMIT` and `RESOLUTION_LOOKUP_BUDGET` (`name_resolution.rs`), `EXPANDED_SEGMENT_LIMIT` and `GROUP_DEPTH_LIMIT` (`use_tree.rs`, refusing with `UseTreeError::TooLarge` and `UseTreeError::TooDeep`), and `INLINE_MODULE_DEPTH_LIMIT` (`module_source.rs`), all under `xtask/src/source_structure/import_direction/`. The law `the_policy_the_resolver_runs_with_has_the_committed_digest` builds the policy from those constants, so changing any of them fails it until this page and the fixtures change with it.

The preimage for `main` is 211 bytes and its digest is
`95bc7e866cf89b8ead3a9828893b913d454ff8f6b205c37a144cea80b154d4ec`.

The golden policy with one register entry (file
`src/store/reference_port_tests.rs`, name `ReferenceStore`, owner
`flyingrobots`, retirement issue `flyingrobots/keep#255`, decision record
`docs/adr/0004-hexagonal-boundary-architecture.md`) and a ceiling of `1` has
a preimage of 359 bytes and the digest
`e3826e43149adf6450fa4a0d1770c97d216d687531c219021a280c416148da24`.

The first bytes of the `main` preimage show the layout: the domain and its
zero byte, then `00 00 00 1e`, the 30-byte length of the mechanism
identifier, then the identifier.

### What is in the policy and what is not

In, because changing it can change the verdict on unchanged source:

- the mechanism and its rule version;
- the boundary: the source prefix, the crate root file whose `mod`
  declarations root the module tree the checker reads, and the adapter
  module's name;
- the governed modules;
- the exception register, entry by entry, and its ceiling;
- the seven bounds that turn a pass into a refusal.

Out:

- **The checked commit.** It is a separate member, so two commits checked
  under the same rules share a digest.
- **The checker version.** It is a separate member. A rule change that alters
  what the mechanism reports raises the rule version, which is in the policy;
  a release that changes nothing about the rules does not move the digest.
- **A register entry's rationale.** It is free prose that explains an entry
  and does not decide what the entry admits.
- **Known limitations.** They describe the mechanism's reach and do not
  decide a verdict.
- **The adapter name set of the name-set law.** That mechanism does not exist
  on `main`. It takes a mechanism identifier of its own, and the preimage for
  that identifier adds the name set. Acceptance criterion 2 of #282, that changing any policy input changes the digest, applies to the effective policy inputs of the mechanism being evaluated, and the adapter name set is not an input of `keep.import-direction.resolver`, so no law here mutates it and none claims to. The obligation to show that the name set moves the digest transfers to [#288](https://github.com/flyingrobots/keep/issues/288), which implements the name-set law.
- **The order in which a caller lists governed modules.** The preimage sorts
  them.
- **The limits outside the resolver.** The decision record byte limit (1 MiB, `DECISION_RECORD_BYTE_LIMIT` in `xtask/src/source_structure/decision_record.rs`) and the Git path stream limit (16 MiB, `GIT_PATH_STREAM_LIMIT_BYTES` in `xtask/src/git_inventory/path_stream.rs`) can turn a pass into a refusal, as the resolver's bounds can, but #282 scopes the policy's bounds to the source bound and the resolver's budgets, and these limits are neither: they bound the checker's inputs (the decision records and the Git path listing), not the rules applied to source.

The converse holds too: a change to checked source that is not a policy input does not move the digest. The law `a_comment_in_src_layout_leaves_the_policy_digest_unchanged` builds a scratch Git repository from the checkout's `src/lib.rs`, `src/layout/mod.rs` and decision records, computes the digest the way the live-policy law does, appends a comment to `src/layout/mod.rs`, and requires the same digest, which must also be the committed one. It was calibrated by temporarily folding the length of `src/layout/mod.rs` into the mechanism identifier, which made it fail with two digests. The law covers the path that builds the policy today; the emitter (#283) must build its policy the same way for the claim to hold of emitted witnesses.

A policy input left out of the preimage would make two different rule sets
look identical. The law `changing_any_one_policy_input_changes_the_digest`
changes each of 22 inputs in turn and destructures the policy without a rest
pattern, so a new input does not compile until it has a mutation there.

### Mechanism identifiers

| Identifier | Rule version | Mechanism |
| --- | --- | --- |
| `keep.import-direction.resolver` | `1` | The resolver under `xtask/src/source_structure/import_direction/` |

No production code names the identifier or the rule version yet. They are
stated in one test, the law that binds the committed digest to the
resolver's constants
(`xtask/src/source_structure/import_direction/tests/witness_policy.rs`),
until emission (#283) gives them a production home.

`rule_version` is a `u32` in the preimage, so the record admits `0` to
`4294967295` although the profile's integers reach 2^53 - 1.

## Carrying a witness on Parley-vous

The record is shaped to ride the Parley-vous protocol (specification v0.3)
without redesign. Keep does not depend on Parley-vous and does not speak the
protocol yet; that is issues
[#277](https://github.com/flyingrobots/keep/issues/277) and
[#278](https://github.com/flyingrobots/keep/issues/278).

What the specification says:

- Every line carries `event`, `t`, `seq`, `run` and `_schema`, and
  `_schema` is `{ "id", "version" }` naming the schema the line validates
  against (section 1.3).
- A command declares the message types it emits by `{ "id", "version" }`
  under `emits`, and publishes each schema in a `schema` line (sections 4.1
  to 4.3).
- A tool may define its own result schema; a reader that ships no schema for
  a tool-owned result must not validate it against another (section 4.6).
- Every integer field has a maximum of 9,007,199,254,740,991.
- A record whose UTF-8 serialization exceeds 65,536 bytes may move to a
  sidecar (section 5).

What is Keep's choice:

- **The witness sits under a member named `value`.** The specification
  defines no `value` member and does not say where a tool's result goes in
  its line. `value` appears once, in the example schema for
  `theme-book.count` in section 4.2. Keep follows that example. The protocol
  permits it, because a tool's result line is described by the tool's own
  schema, and does not require it.
- The line's `event` is `result`, also from that example.
- [`keep.architecture.witness.schema.json`](keep.architecture.witness.schema.json)
  describes the whole result line, with the witness as the schema of
  `value`.
- No witness member, at any depth, is named `event`, `t`, `seq`, `run`,
  `value`, `_schema`, `inv`, `session`, `tool` or `v`, so the record could be
  flattened into a line later without a clash.
- The witness bound keeps every witness on one line.

Only the bytes of the `value` are canonical. The line around them belongs to
Parley-vous, which fixes no canonical JSON for a line.

The schema is open, as Parley-vous schemas are: it does not set
`additionalProperties`. The Keep decoder is closed and admits exactly version
`1.0.0`.

Of the line around the witness, the schema constrains only `event`, which must be `result`, and `_schema`, whose `id` and `version` must be `keep.architecture.witness` and `1.0.0`. It declares `t`, `seq` and `run` and requires them, because every line carries them and Ajv's strict mode refuses a required member the schema does not declare, but it constrains none of them. These Parley-vous constraints on the line stay outside this schema, for a Parley-vous reader to enforce:

- the type, form and meaning of `t`, `seq` and `run`, including the integer maximum of 9,007,199,254,740,991 for `seq` and anything the specification says about their order or consistency across the lines of a run;
- the members a line may carry beyond those named here, among them `inv`, `session`, `tool` and `v`, which the open schema admits without describing;
- the framing and serialization of a line, which Parley-vous does not make canonical and a schema cannot state;
- the 65,536-byte limit past which a record may move to a sidecar.

### The check that the golden witnesses are valid

The schema describes a whole result line, so the golden witnesses are validated inside result lines. Two checks show it.

1. **JSON Schema validation.** `cargo xtask documentation-integrity-check`, which the `documentation` CI job runs, validates the fixtures under [`conformance/architecture-witness/v1/schema/`](../../../conformance/architecture-witness/v1/README.md#schema-validation-fixtures) with `ajv` 8.20.0, JSON Schema Draft 2020-12 in strict mode, through the adapter `scripts/documentation-tools/keep-witness-schema.mjs`, which reports each fixture valid or invalid and exits with a separate code when the schema does not compile or a fixture cannot be read, so neither counts as a rejection. The four golden witnesses, each the `value` of a representative result line under `accepted/`, must be reported valid. The fixtures under `rejected/`, which each break one constraint (an uppercase policy digest, no governed modules, a rule version over `4294967295`, an unknown tree word), and the four bare golden witnesses, which are not result lines, must each be reported invalid. The fixture lists and their admission are in `xtask/src/documentation_integrity/execution/witness_schema.rs`; the [toolchain page](../../dependencies/documentation-toolchain.md#the-witness-schema-adapter) records the pin and the adapter's contract.
2. **Schema agreement with the decoder.** The laws in `xtask/src/architecture_witness/tests/schema_agreement.rs` hold each object's members and the vocabularies to the decoder, and `every_schema_constraint_equals_the_decoder_constant_it_states` in `schema_constraints.rs` holds every other keyword the schema uses (`type`, `const`, `enum`, `pattern`, `minLength`, `maxLength`, `minItems`, `minimum`, `maximum`) to the decoder's constants. Any keyword that law does not compare, such as `additionalProperties`, `uniqueItems` or `format`, fails it until it is compared. `each_accepted_fixture_carries_its_golden_witness_unchanged` requires each accepted line to carry its golden witness byte for byte.

### Where schema validation and the decoder differ

Schema validation is weaker than canonical decoder admission, and the decoder governs. Each known difference is a fixture under `differences/` that the validator must report valid and a law must show the decoder refusing:

| Difference | Fixture | Decoder law |
| --- | --- | --- |
| `maxLength` counts characters; the decoder counts UTF-8 bytes. 128 `é` are 128 characters and 256 bytes. | `multibyte-over-byte-bound` | `a_name_within_the_schema_character_bound_and_over_the_byte_bound_is_refused` |
| The schema states no array order. | `unsorted-violations` | `violations_out_of_order_are_refused_though_the_schema_admits_them` |
| The schema is open; the decoder is closed. | `unknown-member` | `an_unknown_member_is_refused_though_the_open_schema_admits_it` |
| The schema states no control-character rule. | `c1-control-character` | `a_c1_control_character_is_refused_though_the_schema_admits_it` |
| The schema states no path profile. | `parent-segment-path` | `a_path_with_a_parent_segment_is_refused_though_the_schema_admits_it` |
| A validator sees parsed values, so a repeated member is invisible to it. | `duplicate-member` | `a_repeated_member_is_refused_though_the_schema_admits_it` |
| A validator sees parsed values, so a noncanonical spelling is invisible to it. | `noncanonical-whitespace` | `whitespace_outside_the_profile_is_refused_though_the_schema_admits_it` |

The decoder laws are in `xtask/src/architecture_witness/tests/schema_fixtures.rs`. A difference found later becomes a fixture and a law here.

## Evidence

Run the laws with:

```bash
cargo test -p xtask --locked --lib architecture_witness
cargo test -p xtask --locked --test architecture_witness_fuzz
cargo test -p xtask --locked --bin xtask witness_policy
cargo test -p xtask --locked --bin xtask policy_source_independence
cargo test -p xtask --locked --bin xtask witness_schema
cargo xtask documentation-integrity-check
```

| Claim | Law |
| --- | --- |
| Each golden witness re-encodes from its typed value to the committed bytes | `the_clean_witness_encodes_to_its_committed_bytes` and the three beside it |
| `\"`, `\\`, a non-ASCII path and the UTF-8 array order are pinned by bytes | `the_escaped_witness_encodes_to_its_committed_bytes` |
| An array in UTF-16 order where UTF-8 order differs is refused | `an_array_in_utf16_order_where_utf8_order_differs_is_refused` |
| The control set is U+0000 to U+001F and U+007F to U+009F | the eight laws in `tests/text_alphabet.rs` |
| The policy preimage is the committed bytes | `the_main_policy_preimage_is_the_committed_bytes` |
| The policy digest is the committed golden value | `the_main_policy_digest_is_the_committed_golden_value` |
| The digest is the digest of the constants the resolver runs with and of the register the exception ratchet admits from the checkout's decision records | `the_policy_the_resolver_runs_with_has_the_committed_digest` |
| Changing any one policy input changes the digest | `changing_any_one_policy_input_changes_the_digest` |
| A comment added to `src/layout/mod.rs` leaves the digest unchanged | `a_comment_in_src_layout_leaves_the_policy_digest_unchanged` |
| A witness uses only entries of its policy's register | the laws in `tests/register_agreement.rs` |
| Each noncanonical spelling is refused by name | the laws in `tests/canonical_json_refusals.rs` |
| Each single-field mutation of a golden witness is refused by name | the laws in `tests/member_corruption.rs` and `tests/finding_corruption.rs` |
| Encode, decode, encode is stable | `every_generated_witness_survives_encode_decode_encode_unchanged` |
| No single-byte change is admitted as a second spelling | `no_single_byte_change_to_a_fixture_is_admitted_as_another_spelling` |
| The size bound is exact | `a_witness_exactly_at_the_size_bound_is_admitted_and_decodes` and `a_witness_one_byte_over_the_size_bound_is_refused_at_construction` |
| The golden witnesses are valid against the schema inside result lines, and the rejected fixtures and bare witnesses are not | `cargo xtask documentation-integrity-check` (Ajv through `keep-witness-schema`, Draft 2020-12, strict) |
| Every schema keyword equals the decoder constant it states, and an uncompared keyword is refused | `every_schema_constraint_equals_the_decoder_constant_it_states` and the calibration laws beside it |
| Each intentional difference is accepted by the schema and refused by the decoder | the laws in `tests/schema_fixtures.rs`, with the Ajv run |

The decoder has a fuzz target, `fuzz/fuzz_targets/architecture_witness.rs`,
seeded with the four golden witnesses.

### What is not shown

- `WitnessDecodeError::NotCanonical` has no law that reaches it.
- No law checks that the violations and the exceptions used are disjoint.
  The emitter (#283) owes that.
- The generated law uses four fixed seeds and 256 cases. It does not run with
  a random seed.
- No fuzz campaign has run against the target outside hosted CI.
- Byte equality with an RFC 8785 implementation is not tested.
- The schema's identifier pattern for governed modules is held to the decoder's hand-written identifier rule by a hand-stated table of samples, not by running the pattern.
- The result-line members `t`, `seq` and `run` are declared and required but not constrained; they belong to Parley-vous.
- The Ajv run needs the pinned Node tools and the `keep-witness-schema` adapter on `PATH`; without them `cargo xtask documentation-integrity-check` refuses with the tool unavailable, as it does for the other documentation tools.
