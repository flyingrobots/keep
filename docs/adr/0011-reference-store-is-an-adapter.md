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

**The module has two names.** `src/reference` calls itself an adapter: its
module documentation opens "Capacity-bounded, non-durable reference storage
adapter", and the
[reference-store page](../architecture/reference-store/README.md) agrees. The
import-direction law treats it as core: `GOVERNED_MODULES` in
`xtask/src/source_structure/import_direction.rs` lists `reference`, and the
exception list and the
[content-store rationale](../architecture/content-store/rationale.md) call it
"the reference core".

**What it is in code.** `ReferenceStore` is three `BTreeMap`s of chunks,
layouts and blob indexes (`src/reference/store.rs`). It implements every
content-store port (`ContentReads`, `ContentStaging`, `StagedContent` and
`CommitReceipt` in `src/reference/port.rs`), `TransferSource`, and the read
core's `ChunkSource`. It consumes none. It delegates authentication to
`src/authenticated_read`. The module is 17 files and 2,075 lines.

**The exceptions.** The law forbids `src/authenticated_read`, `src/pipeline`,
`src/reference` and `src/store` from naming an item owned by `src/adapters`.
Ten file-and-name pairs name the adapter-owned read errors `RangeReadError`
and `ReconstructionError`: eight in `src/reference` and two in
`src/store/reference_port_tests.rs`. These are the ten exceptions #255 asked
about. On `main` the list in `import_direction/import_exception.rs` holds 13:
the other three name `LayoutDecodePolicy` and `LayoutEncodeError` from three
`src/reference` files, and pull request #253 proposed to retire them by moving
those two types inward.

**Codec calls the law cannot see.** `AdmittedLayout::decode_record` and
`encode_record` are inherent methods implemented under `src/adapters`.
`src/reference` calls `decode_record` twice and `encode_record` three times,
and a test module in `src/authenticated_read/chunk_reader.rs` calls
`encode_record` twice.

**A `LayoutId` needs the encoder.** Every `encode_record` call exists to
obtain a `LayoutId`. The identity is a BLAKE3 hash over the complete canonical
record (`calculate_layout_id` in `src/adapters/layout_record_format.rs`), so
staging cannot name a layout it built without running the encoder.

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

- The import-direction law stops governing `src/reference`. The ports, the
  pipeline and the read core stay governed.
- The ten exceptions are retired and none replaces them. The three further
  entries on `main` sit in `src/reference` files, so the law stops reading
  them in the same change; the list reaches zero.
- The public API and every `LayoutId` value are unchanged.
- Relocation to `src/adapters/reference` follows as a separate mechanical
  change. Until then `src/reference` is neither governed nor under
  `src/adapters`, so governed code can name `ReferenceStore` without the law
  noticing, as `src/pipeline/tests.rs` does today.
- Pull request #253 is on hold. This decision removes the only core consumer
  of the two types it moves inward, `LayoutDecodePolicy` and
  `LayoutEncodeError`, which invalidates its stated justification. Both types
  are to be reassessed by semantic ownership: a relocation stays only if an
  independent domain-level reason exists.
- #236 no longer needs the read errors moved inward to retire its exceptions.

## Not yet established

- The decision was made from the decision reports, not from an inspection
  of diffs. The architecture is approved in principle and each implementation
  still owes its evidence.
- No option was prototyped. The proposed record's sizes for the other options
  were estimates.
- The location and shape of the shared format layer are not designed: which
  module or crate holds it, what it exports, and how the existing
  `encode_record` path comes to use it.
- The facts in Context were read from `main` at `3a9e1b87` and from text
  searches for call sites. Trait implementations on core types inside
  `src/adapters` were not surveyed.
