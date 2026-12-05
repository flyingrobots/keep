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

## Why the read laws are published, and behind a feature

`ContentReads` is public and unsealed, so an adapter can be written outside
the crate. Its read laws were test-only and crate-private, so only Keep's
own two adapters could be held to them. They are now the public module
`keep::conformance::read_laws` (`src/store/read_laws`), compiled only with the
`adapter-conformance` feature, and the reference store and the durable
snapshot run the same public functions as any other adapter (#270).

The feature is additive. With it off, the library has no `conformance` module
and no other item differs. With it on, the module is added and nothing else
changes: the laws call only port methods, so identity, encoding,
verification and durability are untouched. The laws stay out of the default
build because they are test equipment: they materialize whole
reconstructions in memory, which the production read paths do not.

A broken law is a `ReadLawViolation<C>`, generic over the adapter, so the
adapter's errors and receipts are carried as their own types and its error
stays the `source()`. A law takes identities, expected bytes, `ByteRange`
values and a `RefusalOracle` of two function pointers. All of these are
built through existing public constructors; no crate-private constructor
became public.

`ranges_exactly` refuses a fixture with no ranges, or with a range outside
the expected content, as a `FixtureDefect`. The test-only predecessor
passed on an empty list after checking only the past-the-end refusal, and
on a range outside the content it failed through the adapter's refusal or
an assertion. No caller relied on either.

Publishing makes the laws a compatibility surface. `READ_LAW_SUITE_VERSION`
states which suite an adapter passed, and it changes when a law is added,
removed, or changed in what it accepts. `ReadLaw`, `ReadLawObservation`,
each of its variants with fields, `ReadLawFixtureDefect`,
`ReconstructionEntry` and `RefusalProbe` are `#[non_exhaustive]`, so the
read family can gain laws, observations and fields without breaking an
adapter author's tests.

The namespace is `keep::conformance`, a crate-root module that holds one
module per law family. The read laws were first published as
`keep::read_laws`; moving them after a merge would break every adapter
author, so the umbrella exists before the first release. The staging laws
(#272) and the wider conformance laws (#271) arrive as sibling modules with
their own types and their own suite versions. They do not extend the read
family's enums, and they do not move `read_laws`. `RefusalOracle` stays a
struct of two named function pointers: a recogniser cannot capture state,
and a third recogniser would be a breaking change that arrives with a new
suite version.

A violation's `Display` text prints no blob or layout identity, no receipt
and no adapter error. Receipts and errors stay in the observation, in
`Debug` and in `source()`, carried verbatim as the adapter's own types;
what they hold is the adapter's choice. The suite itself adds no stored
bytes to a violation.

Rejected:

- An always-compiled public module. It would put test equipment in every
  production build for no consumer.
- A separate workspace crate. It would need the same public port and
  nothing more, and would add a manifest, a lockfile entry and a release
  unit for about 1,000 lines of source. It remains open if the suite grows
  heavy dependencies.
- A trait the adapter implements to be tested, or a macro that generates
  the tests. The oracle of two function pointers already serves both
  adapters, and a macro hides the calls an auditor has to read.
- A violation that is not generic and boxes or prints the adapter's errors.
  It would stringify evidence early, or lose the receipt types.
- Carrying the differing bytes in a violation. A report would then
  disclose stored content.

## Evidence and compatibility

Transfer, copy, corruption, cancellation, and memory laws exercise both
sources. This is an additive API: it changes no content identity, durable
format, write order, or recovery protocol.
