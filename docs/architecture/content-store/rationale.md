# Content-store port rationale

## Decision

`TransferSource`, `StreamConsumer`, and `TransferSourceError` belong to the
content-store port in `src/store/transfer_source.rs`. The reference store and
the durable snapshot implement the capability; the pipeline in
`src/pipeline` consumes it. Sealing implementations stay with each backend,
so the port imports neither backend.

The pull reader that authenticates each chunk as it is served,
`ChunkReader`, lives in the shared read core (`src/authenticated_read`) next
to `verified_chunk`, because both backends serve chunks through the same
`ChunkSource` lookup and must authenticate them the same way.

The pipeline itself is not an adapter: it owns no technology, imports only
ports (`ContentReads`, `ContentStaging`, `TransferSource`), and coordinates a
caller-supplied `TransferSink`. It therefore lives at `src/pipeline` rather
than under `src/adapters`.

The transfer port expresses a real substitution boundary: a consumer pulls
authenticated bytes from either reference memory or a fenced durable view.
Its semantic identities, borrowed reader, and typed refusals contain no
physical location or serializer value.

## Why the port is sealed

`TransferSource` has a private `Sealed` supertrait, so only Keep can
implement it. `copy_layout` and every other consumer rely on one promise the
trait signature cannot express: each chunk the reader serves was
authenticated against its identity before the consumer saw it. Both
implementations keep that promise the same way, by serving through
`ChunkReader` in the shared read core. An implementation outside the crate
could hand a consumer unauthenticated bytes under a type that claims
otherwise, and the consumer could not tell. Sealing also lets the port gain
methods without breaking an implementor Keep cannot see.

The sealing trait is declared with the port in `src/store/transfer_source.rs`
and implemented beside each backend, in `src/reference` and in the durable
adapter. The port therefore names neither backend, and adding a backend
changes no port file.

## Alternatives rejected

- Keeping the capability in `adapters/pipeline`, as the closed #107 branch
  first did, made reference chunk reads import an adapter-owned error and
  reversed the dependency direction required by
  [ADR-0004](../../adr/0004-hexagonal-boundary-architecture.md). The branch
  corrected this in `652059e` (#127); this salvage starts from the corrected
  shape.
- Keeping `ChunkReader` in `src/reference`, as the branch did, would make the
  durable adapter import the reference adapter for a shared read core.
- Duplicating the capability or its failures per backend would create two
  contracts for the same operation.
- The branch's `tests/transfer_port_architecture.rs` asserted the absence of
  the string `crate::adapters` in two source files. It is not carried over: a
  source-text check cannot observe the dependency direction it names (an
  aliased or re-exported import passes it), which is the evidence gap #168
  records for a similar assertion. Rust module privacy does not enforce the
  direction either, because crate-private adapter items remain nameable
  anywhere in the crate.

## Inward dependency is a checked law

`cargo xtask source-structure-check` holds `src/store`,
`src/authenticated_read`, `src/reference`, and `src/pipeline` to an
import-direction law (`xtask/src/source_structure/import_direction.rs`). It
builds the module tree from the crate root and resolves every `use` leaf and
qualified path, so a rename, a glob, a `super::` path, or a re-export through
the crate root or another module is recognised as the adapter item it names.
Test modules are governed too.

The law landed with a named exception list
(`xtask/src/source_structure/import_direction/import_exception.rs`): 13
file-and-name pairs in which the reference core and two test modules named
`LayoutDecodePolicy`, `LayoutEncodeError`, `RangeReadError`, or
`ReconstructionError`, all owned by #236. The list can only shrink: an
import that is not listed fails the check, a listed import that no longer
occurs fails it as stale, and a law requires the list to equal a set of
permitted pairs it holds by hand. That set is a ratchet: retiring an
exception removes its pair from the list and from the permitted set in the
same change, so restoring a retired import together with its exception fails
the law by name. Only a change that also grows the hand-written set can bring
one back, and that edit is what review sees. The law reads source text
without expanding macros, so it has blind spots; the known ones are recorded in
`xtask/src/source_structure/rationale.md`, and for those inward dependency
remains a review obligation.

Issue #236 moved `LayoutDecodePolicy` and `LayoutEncodeError` into
`src/layout`, which removed three entries from the list and from the
permitted set. Both are built from layout-owned values or from `std` alone,
and the crate root re-exports them from their new home, so no public path
changed.

Ten entries remain, all for `RangeReadError` and `ReconstructionError`,
which were not moved. Each carries a `LayoutDecode(LayoutDecodeError)`
variant, and `LayoutDecodeError` is the record decoder's own vocabulary:
magic, header and entry lengths, reserved bytes, checksum, and a nested
`BlobIdBinaryParseError`. Moving the read errors inward would take that
wire-level vocabulary into the core with them.
`src/authenticated_read/rationale.md` keeps codec and lookup refusals at the
outward read-error boundary for that reason. The variant exists because
`ReferenceStore::reconstruct_record` and `ReferenceStore::read_record_range`
accept encoded records. Until it is decided where those two entry points
belong, the ten entries stand.

That decision also covers a dependency the law cannot see. The record
entry points call `AdmittedLayout::decode_record`, and the reference core
calls `AdmittedLayout::encode_record` to calculate a `LayoutId`. Both are
inherent methods implemented under `src/adapters`, and a method call names
no adapter item, so they pass the law and remain a review obligation.

## Evidence and compatibility

Transfer, copy, corruption, cancellation, and memory laws exercise both
sources. This is an additive API: it changes no content identity, durable
format, write order, or recovery protocol.
