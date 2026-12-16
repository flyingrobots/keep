# ADR-0011: The Reference Store Is an Adapter

- Status: Accepted
- Date: 2026-12-05
- Owners: Keep architecture and the content-store boundary
- Related issue: [#255](https://github.com/flyingrobots/keep/issues/255);
  unblocks [#236](https://github.com/flyingrobots/keep/issues/236); bears on
  [#251](https://github.com/flyingrobots/keep/issues/251) and pull request
  [#253](https://github.com/flyingrobots/keep/pull/253)
- Depends on: [ADR-0004](0004-hexagonal-boundary-architecture.md)

Core defines what is true. Adapters determine how that truth is stored and
retrieved. The compiler should ultimately enforce the distinction.

## Context

This section describes `main` at commit `3a9e1b87`, the tree the decision was
made from. Part of it no longer describes `main`:
[Consequences](#consequences) names what has landed since and what is still
to come. Every `src/reference` path in this section is where the file stood
at that commit. Pull request
[#306](https://github.com/flyingrobots/keep/pull/306) has since moved the
module to `src/adapters/reference`, file names unchanged.

**The module had two names.** `src/reference` calls itself an adapter: its
module documentation opens "Capacity-bounded, non-durable reference storage
adapter", and the
[reference-store page](../architecture/reference-store/README.md) agrees. At
`3a9e1b87` the import-direction law treated it as core: `GOVERNED_MODULES` in
`xtask/src/source_structure/import_direction.rs` listed `reference`, and both
`import_direction/import_exception.rs` and the
[content-store rationale](../architecture/content-store/rationale.md) called
it "the reference core". Pull request
[#298](https://github.com/flyingrobots/keep/pull/298) removed `reference`
from `GOVERNED_MODULES` and that phrase from both files.

**What it is in code.** `ReferenceStore` is three `BTreeMap`s of chunks,
layouts and blob indexes (`src/reference/store.rs`). It implements every
content-store port (`ContentReads`, `ContentStaging`, `StagedContent` and
`CommitReceipt` in `src/reference/port.rs`), `TransferSource`, and the read
core's `ChunkSource`. It consumes none. It delegates authentication to
`src/authenticated_read`. The module is 17 files and 2,075 lines.

**The exceptions.** At `3a9e1b87` the law forbade `src/authenticated_read`,
`src/pipeline`, `src/reference` and `src/store` from naming an item owned by
`src/adapters`. Ten file-and-name pairs named the adapter-owned read errors
`RangeReadError` and `ReconstructionError`: eight in `src/reference` and two in
`src/store/reference_port_tests.rs`. These are the ten exceptions #255 asked
about. The list in `import_direction/import_exception.rs` held 13: the other
three named `LayoutDecodePolicy` and `LayoutEncodeError` from three
`src/reference` files, and pull request #253 proposed to retire them by moving
those two types inward.

**Codec calls the law cannot see.** `AdmittedLayout::decode_record` and
`encode_record` are inherent methods implemented under `src/adapters`.
`src/reference` calls `decode_record` twice and `encode_record` three times,
and a test module in `src/authenticated_read/chunk_reader.rs` calls
`encode_record` twice.

**A `LayoutId` needs the encoder.** Every `encode_record` call exists to
obtain a `LayoutId`. `calculate_layout_id` in
`src/adapters/layout_record_format.rs` hashes five inputs with BLAKE3-256, in
this order: the 16-byte domain `KEEP:LAYOUT:ID\0\0`, the identity-envelope
version, the layout codec, the complete canonical record with its 32-byte
checksum, and the length of that record. The version and the codec are each
a big-endian `u16` of value 1, and the length is a big-endian `u64`. Staging
therefore cannot name a layout it built without running the encoder.

The
[flat chunk layout specification](../formats/flat-chunk-layout-v1/README.md#canonical-layoutid)
is the authority for that preimage, and the
[layout identity derivation map](../architecture/layout-identity-derivation.md)
lists what the derivation depends on. A format layer keeps the existing
`LayoutId` values only if it hashes all five inputs unchanged.

**The durable store is the reference store's twin.** It offers the same
record entry points, `reconstruct_record` and `read_record_range`, from
`src/adapters/durable/layout_reads.rs`, where the decode call is lawful.

## Decision

**The reference store is an adapter.** It implements Keep's storage
contracts. That its medium is process memory gives it no special
architectural status: RAM is a storage technology, not a domain concept. The
reference store is an executable specification of the storage contract, not
the owner of that contract. It is valuable because it is easier to understand
and verify independently, not because it has privileges other implementations
lack.

### `LayoutId` derivation is domain law

The canonical identity preimage and the identity derivation algorithm are
domain law. They are implemented once, in a shared, pure format layer beneath
the core. That does not move every serialization concern there:
storage-specific encoding stays in adapters.

| Concern | Ownership |
| --- | --- |
| What constitutes a valid layout | Core |
| What constitutes layout identity | Core |
| Canonical identity-bearing bytes | Domain format |
| Hash derivation | Domain format |
| Reading bytes from disk | Adapter |
| Maintaining records in memory | Adapter |
| Storage-specific encoding and framing | Adapter |

### Requirements

- MUST classify `ReferenceStore` as an adapter.
- MUST preserve the existing public API and identity derivation behaviour.
- MUST have one authoritative implementation of canonical layout identity
  derivation.
- MUST produce identical `LayoutId` values across every conforming adapter.
- MUST retire the ten architectural exceptions without introducing
  replacement exceptions.
- SHOULD relocate the implementation to `src/adapters/reference` in a
  separate mechanical change.
- SHOULD exercise the reference and durable adapters against the same
  conformance suite.
- SHOULD maintain golden vectors for canonical record bytes and the resulting
  identities.
- COULD extract a separately compilable canonical-format crate when
  justified.
- DON'T duplicate identity calculation across adapters.
- DON'T move an entire codec inward merely because one domain operation needs
  canonical encoding.
- DON'T treat the reference implementation as infallible.

## Alternatives considered

- **A. The reference store is core.** Rejected. It removes two public methods
  and two error variants on both stores to promote an in-memory backend, and
  it needs an amendment to ADR-0004 before it is complete.
- **C. Split it into a governed core and a boundary module.** Rejected. It
  costs what A costs, adds two public error types, and splits by entry point
  where the repository splits by concept.
- **D. Keep the module governed and make the exceptions permanent.** Rejected.
  The exception list never reaches zero, the codec calls stay invisible to
  the law, and the module keeps two names.

## Consequences

- The import-direction law stops governing the reference store. The ports, the
  pipeline and the read core stay governed. This landed in pull request
  [#298](https://github.com/flyingrobots/keep/pull/298) (#281):
  `GOVERNED_MODULES` lists `authenticated_read`, `pipeline` and `store`.
- The ten exceptions are retired and none replaces them. This also landed in
  #298, and the list holds no entry. Ungoverning `src/reference`, where the
  module then lived, retired the eight pairs there and the three further
  entries, which sat in `src/reference` files too. It could not retire the
  two pairs in `src/store/reference_port_tests.rs`, because `src/store`
  stays governed. #298 retired those by moving that file beside the
  reference store, where it runs the same port laws. It is now
  `src/adapters/reference/port_law_tests.rs`.
- The public API and every `LayoutId` value are unchanged. Pull request
  [#297](https://github.com/flyingrobots/keep/pull/297) (#276) added laws
  that hold the reference store and the durable snapshot to the frozen
  identities in `conformance/layout/v1/layouts.tsv`.
- Relocation to `src/adapters/reference` landed as a separate mechanical
  change in pull request
  [#306](https://github.com/flyingrobots/keep/pull/306) (#289), with the
  public API unchanged. Between #298 and #306 the module was neither
  governed nor under `src/adapters`, so governed code could name
  `ReferenceStore` without the law noticing, as `src/pipeline/tests.rs` did
  at `3a9e1b87`. Pull request
  [#302](https://github.com/flyingrobots/keep/pull/302) (#279) moved the
  laws in that file that need a store beside the reference store; they are
  now in `src/adapters/reference/pipeline_law_tests.rs`. Since #306 the law
  refuses a governed module that names a reference-store item.
- As a descendant of `adapters`, the reference store can now name items
  the other adapters keep private to that layer, including trusted
  constructors and `calculate_layout_id`. It uses none, and only review
  stops a later change from using one. The module documentation of
  `src/adapters/reference/mod.rs` records this.
- The shared format layer is not built. #286 decides where it lives and #287
  moves the derivation there.
- Pull request #253 is on hold. This decision removes the only core consumer
  of the two types it moves inward, `LayoutDecodePolicy` and
  `LayoutEncodeError`, which invalidates its stated justification. Both types
  are to be reassessed by semantic ownership: a relocation stays only if an
  independent domain-level reason exists. #290 tracks the reassessment.
- #236 no longer needs the read errors moved inward to retire its exceptions.

## Not yet established

- The decision was made from the decision reports, not from an inspection
  of diffs. The architecture is approved in principle and each implementation
  still owes its evidence.
- No option was prototyped. The proposed record's sizes for the other options
  were estimates.
- The location and shape of the shared format layer are not designed: which
  module or crate holds it, what it exports, and how the existing
  `encode_record` path comes to use it. #286 owns that design.
- The facts in Context were read from `main` at `3a9e1b87` and from text
  searches for call sites. Trait implementations on core types inside
  `src/adapters` were not surveyed for this record. The
  [layout identity derivation map](../architecture/layout-identity-derivation.md)
  has since listed the adapter-side `impl` blocks on `LayoutId`,
  `AdmittedLayout`, `BlobId` and `StorageProfileId`.
