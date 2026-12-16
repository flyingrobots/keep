# ADR-0013: Canonical Layout Format Layer

- Status: Accepted
- Date: 2026-12-05
- Owners: Keep layout identity, the canonical layout record, and the
  core/adapter boundary
- Related issue: [#286](https://github.com/flyingrobots/keep/issues/286),
  [#290](https://github.com/flyingrobots/keep/issues/290) with pull request
  [#253](https://github.com/flyingrobots/keep/pull/253), and
  [#300](https://github.com/flyingrobots/keep/issues/300); carried out by
  [#287](https://github.com/flyingrobots/keep/issues/287) and
  [#301](https://github.com/flyingrobots/keep/issues/301)
- Depends on: [ADR-0002](0002-separate-identity-from-physical-storage.md),
  [ADR-0004](0004-hexagonal-boundary-architecture.md), and the accepted
  records ADR-0011 (the reference store is an adapter) and ADR-0012
  (compiler-enforced import direction), which are not yet on `main`
- Amends: ADR-0004 §Decision (where codecs live) and its last consequence
  (`blob` "owns only identity calculation"); ADR-0002 §`LayoutId` (which
  version the envelope's `identity_version` is)

This record decides three things: where the code that derives a `LayoutId`
lives, what happens to the two types pull request #253 moved, and which
version the `LayoutId` preimage binds. It changes no code. Each decision is a
commitment that a later pull request carries out and proves; until then the
[Facts](#facts) section describes the tree.

## Context

The ruling of 2026-12-05 made the canonical identity preimage and the
identity derivation algorithm domain law:

> The implementation of that law may live in a shared, pure format module
> beneath the core. That does not mean every serialization concern belongs
> there.

It assigns "canonical identity-bearing bytes" and "hash derivation" to a
domain format, and "reading bytes from disk", "maintaining records in memory"
and "storage-specific encoding and framing" to adapters. It requires one
authoritative derivation, an unchanged public API, no replacement
architectural exceptions, and no trusted constructor made reachable by
untrusted callers. It forbids moving an entire codec inward because one
domain operation needs canonical encoding.

Two investigations mapped the code against that ruling and left questions
open:

- the [layout identity derivation map](../architecture/layout-identity-derivation.md)
  could not assign five items to one owner: the decoder, the version constant
  used for two meanings, the returned record type, the coordinate codecs, and
  whole-record materialization;
- the [preimage version finding](../architecture/layout-identity-preimage-version.md)
  asked whether the identity-envelope version and the record format version
  are one version or two.

The ruling also put pull request #253 on hold: it moved `LayoutDecodePolicy`
and `LayoutEncodeError` into the core because the reference store, then
governed as core, named them. ADR-0011 made the reference store an adapter,
which removed that reason.

### Facts

Every `path:line` in this record is at commit
`88e145115155faa851a4d9658bec349a5aca22a2`, the parent of the commit that adds
this record. That commit is `main` at `ff4164b0` plus the pending pull
requests this branch is stacked on. Each fact was read or run there on
2026-12-05; none is taken from the investigations without a check.

**The derivation.**

- `calculate_layout_id` (`src/adapters/layout_record_format.rs:42-50`,
  `pub(super)`) is the only function that hashes the `LayoutId` preimage. Its
  callers are the encoder (`src/adapters/layout_record_encoder.rs:45`) and the
  decoder's expected-identity check
  (`src/adapters/layout_record_decoder.rs:160`).
- It hashes `LAYOUT_ID_DOMAIN`, then `FORMAT_VERSION`
  (`layout_record_format.rs:45`), then `LAYOUT_CODEC`, the record and its
  length.
- The record it hashes embeds the 59-byte binary `BlobId` of the target,
  written by `BlobId::encode_binary`
  (`src/adapters/layout_record_encoder.rs:66`,
  `src/adapters/blob_id_binary.rs:19-31`).
- `src/adapters/layout_record_format.rs` is imported by four files, all in
  `src/adapters`: `layout_record_encoder.rs:3`, `layout_record_decoder.rs:4`,
  `layout_header_decoder.rs:4` and `layout_record_framing.rs:3`. The three
  decoder files import constants, `record_length`, `record_checksum` and
  `calculate_layout_id`, and nothing else from it.

**Who derives an identity.**

- Five production sites call `AdmittedLayout::encode_record` and keep only
  `.id()`: `src/adapters/reference/ingestion.rs:112`,
  `src/adapters/reference/range_read.rs:125`,
  `src/adapters/reference/reconstruction.rs:92`, and
  `src/adapters/durable/layout_reads.rs:34` and `:94`. All five are under
  `src/adapters`.
- Two test sites do the same in a governed module:
  `src/authenticated_read/chunk_reader.rs:206` and `:233`, inside the
  `#[cfg(test)]` module that starts at line 144.
- No other file in `src` outside `src/adapters` calls `encode_record`,
  `decode_record`, `with_expected_id` or `parse_binary`
  (`git grep -n 'encode_record\|decode_record\|with_expected_id\|parse_binary' -- src ':!src/adapters'`
  prints only the two test lines). No production code in a governed module
  derives a `LayoutId` today.

**The import-direction law.**

- `GOVERNED_MODULES` is `["authenticated_read", "pipeline", "store"]`
  (`xtask/src/source_structure/import_direction.rs:86`). `layout` and `blob`
  are not governed.
- The exception register is empty
  (`xtask/src/source_structure/exception_register.rs:16`).
- With `"blob"` and `"layout"` added to `GOVERNED_MODULES` in an uncommitted
  copy of the tree, `cargo xtask source-structure-check` exits 0: neither
  module names an adapter item today. In the same copy,
  `cargo test -p xtask --locked --bin xtask -- import_direction architecture_zoo`
  reports 78 passed and 57 failed, where the unchanged tree reports 135
  passed. Of the 57, 54 are `import_direction` tests whose fixture crate
  declares no `blob` module, so the law refuses it ("import-direction law
  governs `crate::blob`, which the crate no longer declares"). The other
  three are the architecture-zoo resolver tests: the zoo's own governed list
  (`xtask/src/architecture_zoo.rs:43`) no longer equals the law's, and the
  recorded behaviour of the corpus no longer matches.
- The architecture-zoo corpus uses `layout` as its module outside the
  governed set. Its base crate declares `pub mod layout`
  (`conformance/architecture-zoo/v1/base/src/lib.rs:8`) beside the three
  governed modules, and 36 files under `conformance/architecture-zoo/v1`
  name `layout`, among them the fixtures `alias-in-ungoverned-module` and
  `glob-ungoverned-facade`.

**What the decisions move, and its visibility today.**

<!-- markdownlint-disable MD013 -->

| Item | Site | Visibility today |
| --- | --- | --- |
| Format constants `MAGIC` through `RESERVED` | `src/adapters/layout_record_format.rs:5-18` | `pub(super)`: all of `crate::adapters` |
| `CHECKSUM_DOMAIN`, `LAYOUT_ID_DOMAIN` | `layout_record_format.rs:19-20` | private to the file |
| `record_length`, `record_checksum`, `calculate_layout_id` | `layout_record_format.rs:22`, `:29`, `:42` | `pub(super)` |
| The encoder: `encode_layout`, `append_header`, `append_entries`, `verify_emitted_length` | `src/adapters/layout_record_encoder.rs:12-92` | `encode_layout` is `pub(super)`; the rest are private |
| `CanonicalLayoutRecord` | `src/adapters/layout_record.rs:14` | `pub`; `keep::CanonicalLayoutRecord` (`src/lib.rs:94`) |
| `CanonicalLayoutRecord::from_parts` | `layout_record.rs:20` | `pub(super)`; one caller, `layout_record_encoder.rs:46` |
| `AdmittedLayout::encode_record` | `layout_record.rs:56-69` | `pub` inherent method |
| `LayoutEncodeError` | `src/adapters/layout_encode_error.rs:10` | `pub`; `keep::LayoutEncodeError` (`src/lib.rs:111`) |
| `BlobId::BINARY_LENGTH`, `BlobId::encode_binary` | `src/adapters/blob_id_binary.rs:13`, `:19` | `pub` |
| `BINARY_MAGIC`, `IDENTITY_VERSION`, `HASH_ALGORITHM` for `BlobId` | `blob_id_binary.rs:6-8` | `pub(super)` |

<!-- markdownlint-enable MD013 -->

**What stays, and its visibility today.**

- The decoder is five files and 1,018 lines: `layout_record_decoder.rs`
  (192), `layout_header_decoder.rs` (193), `layout_record_framing.rs` (120),
  `layout_decode_error.rs` (213) and `layout_decode_error_display.rs` (300).
  `AdmittedLayout::decode_record` is `pub`
  (`src/adapters/layout_record_decoder.rs:186`).
- `LayoutDecodePolicy` (`src/adapters/layout_decode_policy.rs:12`) and
  `LayoutDecodeError` (`src/adapters/layout_decode_error.rs:12`) are `pub`
  and re-exported at the crate root (`src/lib.rs:111`).
- Every use of `LayoutDecodePolicy` in `src` is under `src/adapters`: the
  decoder, four sites that build one with an expected identity
  (`segment_record_admission.rs:18`, `blob_verification.rs:76`,
  `durable/snapshot.rs:240`, `retention/closure_verifier.rs:74`) and four
  record entry points that accept one from the caller
  (`reference/range_read.rs:148`, `reference/reconstruction.rs:114`,
  `durable/layout_reads.rs:60` and `:115`). No governed module and no port
  names it.
- `LayoutId`'s binary codec (`src/adapters/layout_id_binary.rs`) and text
  codec (`src/adapters/layout_id_text.rs`), and `BlobId::parse_binary`
  (`src/adapters/blob_id_binary.rs:42`).
- Other users of `BlobId::encode_binary`:
  `src/adapters/retention/root_encoder.rs:62` and `:117`, and
  `src/adapters/retention/root_anchor_order_prefix.rs:38`.
  `src/adapters/retention/root_anchor_prefix.rs:10-12` reads the three
  `BlobId` constants.

**Trusted constructors.** `LayoutId::from_validated_parts`
(`src/layout/id.rs:18`), `LayoutRecordLength::from_wire`
(`src/layout/record_length.rs:22`), `BlobId::from_validated_parts`
(`src/blob/id.rs:60`) and `StorageProfileId::from_validated_digest`
(`src/profile/id.rs:16`) are `pub(crate)`.
`segment_record_admission::from_layout`
(`src/adapters/segment_record_admission.rs:36-42`) writes
`CanonicalLayoutRecord::id` into a segment record header without recomputing
it, so `from_parts` is the constructor that identity rests on.

**The versions.**

<!-- markdownlint-disable MD013 -->

| Constant or literal | Site | Used by |
| --- | --- | --- |
| `FORMAT_VERSION` | `src/adapters/layout_record_format.rs:6` | The header field (`layout_record_encoder.rs:56`), the header check (`layout_header_decoder.rs:60-67`), the checksum preimage (`layout_record_format.rs:35`) and the identity preimage (`layout_record_format.rs:45`) |
| `IDENTITY_VERSION` | `src/adapters/layout_id_binary.rs:7` | `LayoutId::encode_binary` (`:24`), the parse check (`:91-99`), and the retention root-anchor check (`retention/root_anchor_prefix.rs:14`) |
| `LAYOUT_CODEC` | `layout_record_format.rs:7` and `layout_id_binary.rs:8` | Two definitions, both `1`; the second is also read at `retention/root_anchor_prefix.rs:15` |
| `LAYOUT_ID_DOMAIN` and `BINARY_MAGIC` | `layout_record_format.rs:20` and `layout_id_binary.rs:6` | The same 16 bytes, defined twice; the second is also read at `retention/root_anchor_prefix.rs:13` |
| `VERSION = "v1"` | `src/adapters/layout_id_text.rs:12` | The text coordinate; a string with no link to either integer |
| Oracle literals `1_u16` | `tests/layout_oracle/support.rs:113`, `:131`, `:132`, `:137`, `:138` | In order: the format version in the checksum preimage, the envelope version and the codec in the identity preimage, and the `identity_version` and `layout_codec` of the binary coordinate |

<!-- markdownlint-enable MD013 -->

- The specification writes the preimage's first integer as the literal
  `u16be(1)` and calls it "the layout identity-envelope version"
  (`docs/formats/flat-chunk-layout-v1/README.md:53-64`). It names the binary
  coordinate's field `identity_version` (line 106) and puts the header's
  `format_version` at offset 16 (line 150). ADR-0002 names the same envelope
  field `identity_version` (lines 63-85) and does not mention a record format
  version.
- `validate_format_version` refuses every header whose version is not
  `FORMAT_VERSION` (`src/adapters/layout_header_decoder.rs:60-67`).
- With line 45 of `layout_record_format.rs` changed to hash
  `layout_id_binary::IDENTITY_VERSION` in the uncommitted copy,
  `cargo test --locked --test layout_record --test layout_oracle --test
  layout_decode --test layout_id --test layout_mutations --test
  layout_properties --test adapter_layout_identity` passes in a debug build
  (25 tests) with no file under `conformance/layout/v1/` changed. A release
  build was not run.

## Decision

### The format layer is a private submodule of the core layout module

The canonical layout format layer is `src/layout/canonical_record/`, a
private submodule of `src/layout`. It holds what enters the `LayoutId`
preimage and nothing else.

**Moves into `src/layout/canonical_record/`:**

- from `src/adapters/layout_record_format.rs`: every constant,
  `record_length`, `record_checksum` and `calculate_layout_id`;
- from `src/adapters/layout_record_encoder.rs`: the whole encoder;
- from `src/adapters/layout_record.rs`: `CanonicalLayoutRecord` and the
  `impl AdmittedLayout` block that defines `encode_record`;
- `LayoutEncodeError`.

**Moves into `src/blob`:** `BlobId::encode_binary`, `BlobId::BINARY_LENGTH`
and the three constants `BINARY_MAGIC`, `IDENTITY_VERSION` and
`HASH_ALGORITHM`. Those 59 bytes are inside the layout preimage, so the core
emits them.

**Stays in `src/adapters`:** the decoder (the five files above),
`LayoutDecodePolicy`, `LayoutDecodeError`, the `LayoutId` binary and text
codecs, and `BlobId::parse_binary`. These files import the constants, the
record length, the checksum and the derivation from the core. They do not
redefine them.

**The rule.** Bytes that enter an identity preimage are emitted by the
concept's core module. Parsing untrusted bytes, and every other encoding,
stay at the boundary.

**Governed modules.** `layout` and `blob` become governed modules of the
import-direction law, so neither may name an item that `src/adapters`
defines.

**Trusted constructors.** No trusted constructor widens.
`CanonicalLayoutRecord::from_parts` moves with the encoder and becomes
private to the submodule, which is narrower than today's `pub(super)` over
all of `crate::adapters`. `LayoutId::from_validated_parts`,
`LayoutRecordLength::from_wire`, `BlobId::from_validated_parts` and
`StorageProfileId::from_validated_digest` keep their visibility.
`calculate_layout_id`, `record_checksum`, `record_length` and the constants
the decoder reads become `pub(crate)`. `calculate_layout_id` is not a trusted
constructor: a `LayoutId` proves coordinate shape only
(`src/layout/id.rs:9-10`), and the public `LayoutId::parse_binary` already
builds any well-formed value.

**One identity operation.** The five production call sites that encode a
record only to keep its identity, and the two test sites, call one
crate-private operation on `AdmittedLayout` that returns
`Result<LayoutId, LayoutEncodeError>`. It is implemented as
encode-then-`id()`, so there is still one derivation, and the public
`LayoutEncoding` error variants keep their meaning. Whether the operation
streams the record into the hashers without materializing it is decided
later, by a benchmark.

**The public API is unchanged.** `keep::CanonicalLayoutRecord`,
`keep::LayoutEncodeError`, `AdmittedLayout::encode_record`,
`BlobId::encode_binary` and `BlobId::BINARY_LENGTH` keep their paths and
signatures; `src/lib.rs` re-exports them from `layout` and `blob` instead of
`adapters`.

**The reading of "beneath the core".** The ruling places the format module
"beneath the core". Inside one crate that is not literally satisfiable: the
encoder takes an `AdmittedLayout` and returns a `LayoutId`, both core types,
so it cannot sit below the module that defines them. This record reads the
phrase as "innermost, importing nothing outward". That is a reading of the
ruling, not its wording. Only a separate crate written over primitives is
literally beneath, and that is the crate-boundary question.

**The five unassigned items of the derivation map** are assigned as follows:

1. The decoder stays in `src/adapters`. Once the derivation is in the core,
   its identity verification is two core operations in sequence: derive from
   the bytes, then `LayoutId::verify_expected`.
2. The version constant: see
   [the third decision](#the-identity-envelope-version-is-not-the-records-format-version).
3. `CanonicalLayoutRecord`: the one implementation returns the record. The
   identity operation is a thin operation on top of it.
4. The coordinate codecs: only `BlobId::encode_binary` travels. The
   `LayoutId` codecs define how an identity is written, and the derivation
   does not use them.
5. Materialization is a property of this encoder, not of the derivation's
   contract. The specification defines a digest over `P`, not a buffer.
   `LayoutEncodeError` stays the encoder's failure type.

### Pull request #253 is withdrawn

- **`LayoutEncodeError` moves with the encoder** into
  `src/layout/canonical_record/`. It is the failure of emitting the canonical
  record, which the ruling makes domain law. That reason does not depend on
  the reference store. Moving it alone, as #253 did, would leave a core error
  whose only producer is in `src/adapters`.
- **`LayoutDecodePolicy` stays in `src/adapters`.** Ownership follows the
  operation it configures, and every consumer is an adapter. That it holds
  only core values means it could move, not that it should.
- **The rest of #253 is dead.** Its exception-list edits target a register
  that is already empty, and its `src/layout/mod.rs` wording ("live here
  because the core names them") no longer describes the reason.

### The identity-envelope version is not the record's format version

The specification and ADR-0002 already call the preimage's first integer the
identity-envelope version, the same fact as the binary coordinate's
`identity_version`. Only the code deviates, by hashing `FORMAT_VERSION`. Both
constants are `1`, so the bytes agree.

**The specification gains this statement**, in
[Canonical `LayoutId`](../formats/flat-chunk-layout-v1/README.md#canonical-layoutid),
after the paragraph that introduces the envelope:

> The identity-envelope version is the `identity_version` field of the binary
> coordinate and the `v1` token of the text coordinate; it is not the record's
> `format_version`. It changes only when the preimage construction or the
> identity hash changes. The record's `format_version` reaches the digest only
> through `P`: the header field at offset 16 and the record checksum preimage.
> Codec `1` fixes `format_version` at `1`, so a different record format
> requires a new layout codec and new `LayoutId` values by migration.

The last sentence is a new normative commitment. It follows the
specification's compatibility section, which already requires a new layout
codec for any change to field order, width, checksum or identity grammar.

**The code is brought into line by a later change.** What happens to each
constant and literal:

<!-- markdownlint-disable MD013 -->

| Item | What happens |
| --- | --- |
| `FORMAT_VERSION` | Kept for the header field, the header check and the checksum preimage. Removed from `calculate_layout_id`. |
| `IDENTITY_VERSION` of `layout_id_binary.rs` | Becomes the one identity-envelope constant, defined beside the derivation. `calculate_layout_id` hashes it; `LayoutId::encode_binary` and `parse_binary` use it. |
| The retention root-anchor check | Reads the same constants. The persisted bytes are unchanged. |
| The text coordinate's `VERSION = "v1"` | Stays a grammar literal. A unit law ties it to the envelope constant. |
| `LAYOUT_CODEC`, defined twice | One definition. The header field, the preimage integer and the coordinate field are the same codec in the specification. |
| `LAYOUT_ID_DOMAIN` and `BINARY_MAGIC` | One definition. ADR-0002 gives the preimage's `layout_magic` the same 16 bytes the specification gives the coordinate's `identity_magic`. |
| The oracle literals | Named constants: one envelope version for lines 131 and 137, one codec for lines 132 and 138, and a separate record format version for line 113. |
| `BlobId`'s `IDENTITY_VERSION`, `CHUNK_IDENTITY_VERSION`, `PROFILE_IDENTITY_VERSION`, and the `BlobId` and profile text `v1` literals | Untouched. They version other identities. |

<!-- markdownlint-enable MD013 -->

**Constraint.** No existing `LayoutId` changes without a migration. The
specification already says migration "writes and verifies a new layout with a
new `LayoutId`; it never rewrites or reinterprets an existing codec-1
identity". The change that splits the constants must show the four frozen
identities and every file under `conformance/layout/v1/` unchanged.

**Calibration owed.** Every one of these values is `1`, so no permanent test
can tell the constants apart. The change that splits them records a
calibration instead: it sets each constant to `2` in turn and shows which
golden laws fail.

### Amendments

- **ADR-0004.** Its decision says "Codecs are confined to ingress and egress
  boundary adapters", and its last consequence says `BlobId`'s binary and
  text codecs moved to `adapters` so that `blob` "owns only identity
  calculation". This record narrows the first and reverses part of the
  second: emitting the bytes that enter an identity preimage is identity
  calculation, so `BlobId::encode_binary` returns to `src/blob` and the
  canonical layout record encoder lives in `src/layout`. Parsing, the text
  codecs and every encoding that enters no preimage stay in `src/adapters`,
  as ADR-0004 decided.
- **ADR-0002.** Its layout envelope defines `identity_version` as the
  "identity-envelope version" and is silent on the record's format version.
  This record adds that the two are separate, that the envelope's
  `layout_magic` and `layout_codec` have one definition each shared with the
  coordinate, and that a different record format takes a new layout codec.
  The envelope and every byte it defines are unchanged.

Both records keep their text. Each carries an "amended by" reference to this
one.

### Reopening triggers

- **The format layer and the decoder.** The crate-boundary spike
  ([#291](https://github.com/flyingrobots/keep/issues/291)) reopens the first
  decision if it shows that the minimum crate partition puts the adapter-side
  inherent implementations on core types in the core crate anyway. The
  decoder and the coordinate codecs then move in that work, and this layer
  is not an intermediate step worth keeping.
- **`LayoutDecodePolicy`.** The decoder moving inward, or a port or a
  governed module needing to name the policy.
- **The envelope version.** A decision that the record's `format_version`
  must move together with the coordinate grammar.

## Alternatives considered

- **A sibling module, `src/layout_format`.** Rejected. It would import
  `AdmittedLayout`, `LayoutId` and `LayoutRecordLength` from `layout`, so it
  would sit above the core, not beneath it. Tying the core's record widths to
  the format constants (#301) would then need a law over two definitions or
  an import cycle between the two modules.
- **Leave the code in `src/adapters` and give the core a port.** Rejected. A
  port for a pure function with exactly one lawful implementation invites a
  second one, and `AGENTS.md` allows a trait only for a real substitution
  boundary. The core still could not name the derivation, which contradicts
  "domain law".
- **A separate crate now.** Rejected for now. The ruling allows a crate
  "when justified", and the spike that would measure it (#291) has not run. A
  crate beneath the core could not call `LayoutId::from_validated_parts`
  without that constructor becoming `pub`, which the ruling forbids.
- **Move the decoder inward as well.** Rejected. It is five files and about
  1,000 lines moved for one operation, which is the "entire codec" the
  ruling says not to move.
- **Amend pull request #253 instead of withdrawing it.** Rejected. Its one
  surviving move lands in a different module for a different reason.
- **Add the specification sentence and leave the code.** Rejected. The
  derivation would still hash the wrong constant, and the hazard would
  return with the first version change.
- **One shared constant for the format version and the envelope version.**
  Rejected. Every record revision would force new coordinates, against
  ADR-0002's envelope, which carries a separate codec field for that purpose.

## Consequences

- This record governs the `LayoutId` preimage, the canonical layout record
  and the `BlobId` binary form as identity surfaces, and the crate-private
  boundary between `src/layout`, `src/blob` and `src/adapters`. It changes no
  byte of any format, no identity and no public path.
- The `BlobId` binary codec is split across the boundary: `encode_binary` in
  `src/blob`, `parse_binary` in `src/adapters`. The same holds for the layout
  record. Encode and decode vocabulary therefore lives in two layers, and
  `src/blob/mod.rs` and `src/layout/mod.rs` must stop saying that they own no
  codec.
- No production code in a governed module derives a `LayoutId` today, so the
  move has two test-only beneficiaries at first. It is made for the law, not
  for a present caller.
- Governing `layout` and `blob` is clean for the crate and not free for the
  law's own tests. The fixture crates of the import-direction laws declare
  no `blob` module, and 57 of the 135 import-direction and architecture-zoo
  tests fail until the fixtures and the zoo's governed list follow. The zoo
  corpus also uses `layout` as its ungoverned module, so governing `layout`
  changes what those fixtures show; they need another ungoverned module, and
  their recorded rows change. That work belongs to the move (#287) and is
  not in its present estimate.
- The decision adds two names to the governed list of a resolver that the
  ruling asks to freeze for feature development. A change to the list is
  configuration, and the ruling answers "govern every module outside
  adapters" with yes, but the fixtures and the corpus have to follow the
  list.
- The import-direction law cannot see a call to an inherent method that
  `src/adapters` defines on a core type. Governing `layout` does not by
  itself prove that the encoder stopped calling an adapter-defined
  `encode_binary`; the move has to show that by where the method is defined.
- The specification statement merges before the code follows it. Until the
  later change, the code hashes `FORMAT_VERSION` where the specification
  names the envelope version. The bytes agree because both are `1`.
- The identity operation still allocates the complete record, up to
  `LayoutRecordLength::MAXIMUM` (46,137,520 bytes), to hash it.
- The work is split into single-outcome changes, in this order: the
  derivation hashes the envelope constant, while both files are still in
  `src/adapters`; `BlobId::encode_binary` moves to `src/blob`; the format
  layer moves (#287); the call sites use the identity operation; the core's
  record widths use the format constants (#301); the benchmark decides
  streaming.

## Not yet established

- **Visibility after the move.** That `from_parts` can be private to the
  submodule, and that `pub(crate)` is enough for everything the decoder
  imports, is reasoning. Nothing was compiled.
- **Public paths after the move.** That every public name resolves at the
  same `keep::` path with the same signature was not built or tested.
- **The full split.** One line was changed in a scratch copy and the layout
  tests passed in a debug build. The whole change (one envelope constant,
  one codec, one domain, the oracle constants) was not made, a release build
  was not run, and the calibration was not performed.
- **Same constant, by reading.** Neither ADR-0002 nor the specification says
  that the preimage's domain and the coordinate's magic, or the three codec
  fields, are one constant. They give the same bytes and names. One
  definition each is this record's reading.
- **The cost of the identity operation.** "Up to 46 MB allocated only to
  hash" is read from the code path. No allocation or peak-memory measurement
  exists.
- **Streaming.** That one emitter feeding the checksum hasher and the
  identity hasher yields the same digests is a design inference. So is the
  claim that streaming would leave the three public `LayoutEncoding` error
  variants unconstructible: it rests on the derivation map's unconfirmed
  inference that only `LayoutEncodeError::Allocation` is reachable from an
  admitted layout.
- **The crate split.** That the adapter-side inherent implementations on
  core types would have to live in the core crate is inferred from Rust's
  inherent-implementation and orphan rules. No prototype exists; #291 owns
  it.
- **Pull requests stacked on #253.** Not checked against GitHub. In the
  local clone, six remote branches contain the head of
  `task/236-move-adapter-types-inward`. Whether any is an open pull request
  based on #253 is unknown.
- **The fixture work.** The experiment changed only the law's governed
  list. It did not add `blob` and `layout` to the fixture crates or to the
  zoo's governed list, so what the law reports for each zoo fixture once
  `layout` is governed, and how many recorded rows change, is not known.
- **The estimates.** About 12 hours for the whole sequence is an estimate
  from file sizes, made before the fixture work above was known.
