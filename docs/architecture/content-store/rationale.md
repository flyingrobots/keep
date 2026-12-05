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
and implemented beside each backend, in `src/adapters/reference` and in the
durable adapter. The port therefore names neither backend, and adding a
backend changes no port file.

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
`src/authenticated_read`, and `src/pipeline` to an
import-direction law (`xtask/src/source_structure/import_direction.rs`). It
builds the module tree from the crate root and resolves every `use` leaf and
qualified path, so a rename, a glob, a `super::` path, or a re-export through
the crate root or another module is recognised as the adapter item it names.
Test modules are governed too.

The reference store is an adapter and lives in `src/adapters/reference`
(#289). The law does not govern it, and it refuses a governed module that
names a reference-store item, as it does for any other adapter item.

The law has a named exception list
(`xtask/src/source_structure/exception_register.rs`), which is empty and
is held to a hand-written ceiling of zero (#285). It landed with 13
file-and-name pairs naming `LayoutDecodePolicy`,
`LayoutEncodeError`, `RangeReadError`, or `ReconstructionError`: 11 in
`src/reference`, where the reference store then lived, and 2 in a test file
under `src/store`. All 13 retired, with no replacement, when the law stopped
governing the reference store and that test file moved beside it (#281); it
is now `src/adapters/reference/port_law_tests.rs`. An import that
is not listed fails the check, and a listed import that no longer occurs
fails it as stale.

The law reads source text without expanding macros, so it has blind
spots; the known ones are recorded in
`xtask/src/source_structure/rationale.md`, and for those inward dependency
remains a review obligation.

## Evidence and compatibility

Transfer, copy, corruption, cancellation, and memory laws exercise both
sources. This is an additive API: it changes no content identity, durable
format, write order, or recovery protocol.
