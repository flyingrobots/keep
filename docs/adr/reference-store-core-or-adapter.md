# Reference Store: Core or Adapter

- Status: Proposed. The decision is open; nothing in this record is in force.
- Date: 2026-12-05, describing the tree at `a8d47164`
- Owners: Keep architecture and the content-store boundary
- Related issue: [#255](https://github.com/flyingrobots/keep/issues/255);
  blocks [#236](https://github.com/flyingrobots/keep/issues/236); bears on
  [#251](https://github.com/flyingrobots/keep/issues/251)
- Depends on: [ADR-0004](0004-hexagonal-boundary-architecture.md)

## Context

**The module has two names.** `src/reference` calls itself an adapter: its
module documentation opens "Capacity-bounded, non-durable reference storage
adapter" (`src/reference/mod.rs:1`), and the
[reference-store page](../architecture/reference-store/README.md) (line 3) and
the [read-core rationale](../../src/authenticated_read/rationale.md) agree. The
import-direction law treats it as core: `GOVERNED_MODULES` lists `reference`
(`xtask/src/source_structure/import_direction.rs:84`), and the exception list
(`import_exception.rs:21`) and the
[content-store rationale](../architecture/content-store/rationale.md) (lines
75 and 108) call it "the reference core".

**What it is in code.** `ReferenceStore` is three `BTreeMap`s of chunks,
layouts and blob indexes (`src/reference/store.rs:41-46`). It implements every
content-store port: `ContentReads`, `ContentStaging`, `StagedContent` and
`CommitReceipt` (`port.rs:30,76,110,127`), `TransferSource`
(`transfer_source.rs:10`) and the read core's `ChunkSource`
(`chunk_source.rs:6`). It delegates authentication to `src/authenticated_read`
(`reconstruction.rs:68,95`, `range_read.rs:96`). Beyond the maps it owns the
streaming ingestion loop (`ingestion.rs:148-345`) and the commit checks
(`staged_blob.rs:90-204`). The module is 17 files and 2,075 lines.

**Adapter-owned names it reaches.** `RangeReadError` and `ReconstructionError`,
re-exported from `adapters` at `src/lib.rs:253`. They are the ten pinned
exceptions (`import_exception.rs:33-47`): eight in `src/reference` (`mod.rs`
and `port.rs` name both; `range_read.rs`, `range_read_tests.rs`,
`reconstruction.rs` and `reconstruction_tests.rs` name one each) and two in
`src/store/reference_port_tests.rs`.

**Adapter-owned methods it calls.** The law cannot see these, because both are
inherent methods on `AdmittedLayout` implemented under `src/adapters`
(`layout_record_decoder.rs:186`, `layout_record.rs:66`):

| Call | Sites in governed modules |
| --- | --- |
| `decode_record` | `reference/reconstruction.rs:120`, `reference/range_read.rs:156` |
| `encode_record` | `reference/ingestion.rs:112`, `reference/reconstruction.rs:92`, `reference/range_read.rs:125`, and a test module at `authenticated_read/chunk_reader.rs:206,233` |

Every `encode_record` call exists to obtain a `LayoutId`. The identity is a
hash over the complete canonical record
(`src/adapters/layout_record_format.rs:42-50`), so no module can name a layout
it built without running the encoder.

**Entry points that take encoded records.** Two:
`ReferenceStore::reconstruct_record` (`reconstruction.rs:111`) and
`read_record_range` (`range_read.rs:145`). Each decodes, then delegates to its
`*_admitted_layout*` sibling. None returns encoded bytes: staging returns a
`StagedBlob` that exposes a `LayoutId` and an `&AdmittedLayout`
(`staged_blob.rs:51,57`). The only callers are integration tests
(`tests/range_read_entrypoints.rs:34,75`, `tests/range_read.rs:134`,
`tests/streaming_cas/refusal_laws.rs:29,60`); a search of `src`, `benchmark`,
`benches`, `fuzz`, `xtask` and the doc examples found no other. The
`ContentReads` port has no record method (`src/store/reads.rs:38-85`).

The durable store offers the same pair from under `src/adapters`, where the
decode call is lawful (`src/adapters/durable/layout_reads.rs:57,112`). It wraps
the same two variants in a box (lines 67 and 123), and
`tests/golden_file_worldline/durable_layout_laws.rs:162,198` match on them.

**Why the read errors are adapter-owned.** Each carries
`LayoutDecode(LayoutDecodeError)` (`range_read_error.rs:25` and
`reconstruction_error.rs:25` in `src/adapters/authenticated_read`).
`LayoutDecodeError` has 30 variants (`src/adapters/layout_decode_error.rs`),
most of them wire vocabulary: magic, format version, codec, flags, header and
entry lengths, reserved bytes, record framing, checksum, and a nested
`BlobIdBinaryParseError`. That variant is the only adapter-owned type either
enum names. `BlobMissing` and `LayoutMissing` are lookup refusals built from
core identities, `LayoutEncoding` carries a type that already lives in
`src/layout`, and the rest translate the read core's `RangeReadFailure` and
`ReconstructionFailure`.

**The asymmetry recorded on the issue.** `LayoutEncodeError` moved inward
under #236, yet it speaks of "the wire grammar" and of an encoder that "emitted
a length different from its checked plan" (`src/layout/encode_error.rs:11,37`),
and only `src/adapters/layout_record_encoder.rs` constructs it.
`src/layout/mod.rs:3-9` justifies the move by saying "the core names them".

**What the law governs.** `src/authenticated_read`, `src/pipeline`,
`src/reference` and `src/store` may not name an item owned by `src/adapters`.
The ten exceptions are a ratchet: a pair can retire, but none can be added. The
[source-structure rationale](../../xtask/src/source_structure/rationale.md)
records the blind spots, including the method calls above.

## Decision

**Open.** The owner chooses among the options below. The chosen option must
treat `decode_record`, `encode_record` and `LayoutEncodeError` alike, and give
`src/reference` one name in its documentation and in the law.

## Options

### A. The reference store is core

- **Code.** It handles only admitted layouts; decoding moves to its callers.
  Delete `ReferenceStore::reconstruct_record` and `read_record_range`. Remove
  `LayoutDecode` from both read errors, then move the enums with their display
  and mapping modules (10 files, 977 lines) into `src/authenticated_read`.
- **Public surface.** Two methods and two variants disappear.
  `keep::RangeReadError` and `keep::ReconstructionError` keep their paths. The
  five test call sites decode first with `AdmittedLayout::decode_record` and
  see `LayoutDecodeError` directly.
- **Exceptions and `decode_record`.** All ten retire and #236 completes. The
  decoder stays in `src/adapters`; no governed module calls it.
- **`encode_record` and `LayoutEncodeError`.** Not solved by the move. Three
  reference calls and two test calls remain, because staging must produce a
  `LayoutId`. A store that is core in more than name needs the identity
  calculation inward: the encoder and its format constants (142 lines) move to
  `src/layout`, where `LayoutEncodeError` then sits beside its constructor. The encoder calls
  `BlobId::encode_binary` (`src/adapters/blob_id_binary.rs:19`), which ADR-0004
  moved out of `blob`, so ADR-0004 needs an amendment that separates
  identity-preimage construction from boundary codecs. Without that, the calls
  stay a review obligation.
- **Durable store.** Its record entry points can no longer build the removed
  variant. They return `DurableReadError::LayoutDecode`
  (`src/adapters/durable/error.rs:101`, documented today for a committed
  record) or a new variant; two test matches change.
- **Size.** Medium to large: about 15 files moved or edited in `src`, five
  tests, one ADR amendment, and every page that calls the module an adapter.
- **Risks.** A public break on both stores. The identity question can stall
  the work halfway, leaving a "core" module that still calls an adapter.

### B. The reference store is an adapter

- **Code.** The law stops governing it; the ports, the pipeline and the read
  core stay governed. Remove `reference` from `GOVERNED_MODULES`. Move
  `src/store/reference_port_tests.rs` (96 lines) out of the governed port
  module; `src/adapters/retention/durable_port_law_tests.rs:14` already runs
  the same `port_laws` against the durable store from the adapter side.
  Replace the two `encode_record` calls in the `chunk_reader.rs` test module
  with `LayoutId::from_validated_parts` (`src/layout/id.rs:18`).
- **Placement.** The law defines an adapter as an item under `src/adapters`.
  Left at `src/reference`, the module is neither governed nor adapter-owned,
  and governed code may name `ReferenceStore` unnoticed, as
  `src/pipeline/tests.rs:20` does today. Moved to `src/adapters/reference`
  (17 files), the law sees those names, and `src/pipeline/tests.rs`
  (322 lines) must move beside the adapter or use a test double, because the
  ratchet admits no new pair.
- **Public surface and durable store.** Unchanged in either placement. The
  crate root re-exports every reference item (`src/lib.rs:230-233`).
- **Exceptions.** Eight retire with the governed-list change and two with the
  test move. #236 closes with the read errors left where they are.
- **`decode_record`, `encode_record`, `LayoutDecode`.** All stay. An adapter
  may call a codec and return codec vocabulary.
- **`LayoutEncodeError`.** After B no governed module names it or
  `LayoutDecodePolicy`; only `src/reference` does (`ingestion_error.rs:9`,
  `reconstruction.rs:5`, `range_read.rs:5`). The reason given in
  `src/layout/mod.rs` no longer holds. Either move `LayoutEncodeError` back
  beside the encoder, which restores symmetry with `LayoutDecodeError` at no
  public cost, or restate why it stays.
- **Size.** Small: one constant, ten exception entries, one or two test files,
  and wording in the two rationales. The directory move is a separate
  mechanical change.
- **Risks.** The streaming ingestion loop is domain logic (chunking, identity,
  limits) that would live in an ungoverned adapter until a durable writer
  needs it; none exists yet (`src/store/mod.rs:10`). The law covers 2,075
  fewer lines.

### C. Split it

A governed core keeps staging, commit and reads over admitted layouts. A
boundary module under `src/adapters` holds the two record entry points.

- **Code.** Move the two methods into an `impl ReferenceStore` block under
  `src/adapters`. The core half still returns the read errors, so the
  exceptions retire only if `LayoutDecode` leaves the enums and they move
  inward, as in A. The record entry points then need a boundary error of their
  own, for example a two-variant enum of `LayoutDecodeError` and the read
  error.
- **Public surface.** The method paths survive. Their error types change, two
  variants disappear, and two public error types are added (four methods and
  the same new types if the durable store follows).
- **Exceptions.** All ten retire.
- **Codec calls.** `decode_record` is called only from the boundary half,
  through one more adapter-side `impl` on a core type, the pattern the issue's
  third point questions. `encode_record` and `LayoutEncodeError` pose the same
  unsolved question as in A.
- **Durable store.** Either follows with the same wrapper error or keeps a
  different error shape for the same operation.
- **Size and risks.** A's moves, plus new error types with display and tests.
  It adds the most public surface, and it splits by entry point where the
  repository asks for a split by concept.

### D. Keep the module governed and make the exceptions permanent

Change no code. Record the ten pairs as a standing floor and close #236. The
ratchet still blocks new imports. The costs are a list that never reaches
zero, method calls that stay invisible, and two names for one module.

### Comparison

| | A. Core | B. Adapter | C. Split | D. Status quo |
| --- | --- | --- | --- | --- |
| Public break | 2 methods and 2 variants removed | none | 2 methods change error type, 2 variants removed | none |
| Exceptions left | 0 | 0 | 0 | 10 |
| Invisible codec calls left in governed code | 5, or 0 if the encoder moves inward | 0 | 5, or 0 if the encoder moves inward | 7 |
| Durable store changes | error variant | none | error type, or diverges | none |
| ADR-0004 amendment | needed for a full solution | no | needed for a full solution | no |
| Size | medium to large | small | large | none |

## Recommendation

This is the drafter's recommendation. It is not the decision. Choose **B**,
and move the module to `src/adapters/reference` as a second change. The code
already answers the question the way the module's own documentation
does. The store implements every port and consumes none, it owns a storage
technology (process memory), and its durable twin offers the same record entry
points from `src/adapters/durable`. The domain logic the two stores share was
extracted into `src/authenticated_read` when the second store arrived, and the
ingestion loop can follow the same route when a durable writer exists. B
changes no public path, retires all ten exceptions, and leaves no codec call in
governed code.

A and C spend a public break to promote an in-memory backend, and neither is
complete until it is decided where `LayoutId` calculation lives. That question
belongs to `src/layout` and deserves its own decision.

## Questions for the owner

1. Is calculating a `LayoutId`, which today means encoding the canonical
   record, domain law or boundary codec? The answer places the encoder and
   `LayoutEncodeError` under every option; A and C cannot finish without it.
2. Under B, should `src/reference` move under `src/adapters`, so that
   "adapter" keeps one meaning in the law, at the cost of moving
   `src/pipeline/tests.rs` or giving the pipeline a test double?
3. Is removing `LayoutDecode` from the two public read errors, and changing or
   deleting the record entry points, an acceptable break for A or C?
4. Should the streaming ingestion loop be extracted into a governed core
   module now, or when the first durable writer needs it?
5. Are adapter-side inherent `impl` blocks on core types (`decode_record`,
   `encode_record`, `parse_binary`) an accepted pattern? The crate boundary
   that #251 weighs would forbid them: Rust requires an inherent `impl` in the
   crate that defines the type.

## Limits of this record

It rests on reading the source at `a8d47164` and on text searches for call
sites. No option was prototyped, so the sizes are estimates. Trait
implementations on core types inside `src/adapters` were not surveyed.
