# Import-direction law mechanism

- Status: Proposed; the decision is open and belongs to the repository owner
- Date: 2026-12-05
- Owners: Keep architecture and repository tooling
- Related issue: [#251](https://github.com/flyingrobots/keep/issues/251)
- Depends on: [ADR-0004](0004-hexagonal-boundary-architecture.md); interacts with
  [#255](https://github.com/flyingrobots/keep/issues/255) and [#236](https://github.com/flyingrobots/keep/issues/236)

**Decision requested:** choose how Keep enforces the import direction from
now on: keep the hand-written resolver (A), replace it with a name-set law
(B), move to a crate boundary (C), or do B now and revisit C (D). The drafter
recommends D. Nothing here is decided.

## Context

[ADR-0004](0004-hexagonal-boundary-architecture.md) requires dependencies to
point inward. `cargo xtask source-structure-check` holds `src/reference`,
`src/store`, `src/pipeline` and `src/authenticated_read` to that rule with a
hand-written Rust lexer and name resolver, because `xtask` has no parser
dependency. Its [rationale](../../xtask/src/source_structure/rationale.md)
calls it "a tripwire, not a proof" and defers the long-term mechanism to this
record. Every number below was measured on commit `a8d47164`.

### The law today

- **Governs** those four modules, test code included (`import_direction.rs:84`).
  It walks the module tree from `src/lib.rs`, resolves every `use` leaf and
  qualified path, and never opens `adapters`.
- **Exceptions:** 10 file-and-name pairs, all `RangeReadError` or
  `ReconstructionError` (`import_direction/import_exception.rs:33`), down from
  13 at landing and ratcheted against a hand-written permitted set.
- **Size:** 20 files and 3,525 lines: 11 production files (2,240 lines) and 9
  test files (1,285 lines, 99 tests). `name_resolution.rs` (361),
  `module_source.rs` (333) and `crate_modules.rs` (322) are past the 300-line
  review threshold.
- **Runtime:** 0.53 to 0.71 s over three runs of the whole source-structure
  check through `cargo`. The law alone was not timed.
- **Bounds enforced:** 1 MiB per source; 16 nested `use` groups; 16 nested
  inline modules; 4,096 path segments per `use` item; 16 nested lookups; 16
  chained globs; 2,000 module files per walk; 1,000 lookups per resolution.
- **Blind spots (seven documented, "not claimed to be complete"):** imports
  from macros defined elsewhere; `include!` in an ungoverned module; a
  re-export sharing a name with a child module; `include` re-exported under
  another name; generic, block-local or wrapping type aliases; `cfg` and
  `cfg_attr`; and inherent methods that adapters implement on core types.
- **Valid Rust refused, in any module outside `adapters`:** a `macro_rules!`
  body containing `use $crate::x;` or `mod name;`; a `cfg_attr` module path
  with no file at the default location; one module placed in two files by
  `cfg`; an imported item named `include`; and a glob that reaches the crate
  root through another glob, which exhausts the 1,000-lookup budget (issue
  #251 comment). CRLF and non-ASCII identifiers are accepted limits.
- **Deviation:** no fuzz target and no property test, against the rule that
  every parser is fuzzed. The owner accepted this on PR #239.

### Review history

`git log` shows 16 commits under the mechanism: 13 from PR #239 (one initial
RED/GREEN pair, five repair pairs, one documentation commit) and 3 from #236.
Issue #251 records five independent review rounds and two review-bot rounds,
each of which found new forms:

- **Silent passes:** `self::super::`, `extern crate self as name`, a type
  alias, `include!` (`82f90316`); opposite-`cfg` globs (`ec65d2f0`).
- **A regression:** `82f90316` kept the `r#` prefix to stop a false refusal,
  which let `crate::r#Name` escape until `319ceede` (read from commit messages).
- **Valid Rust refused or misread:** raw identifiers, `cfg`-twinned inline
  modules (`82f90316`); raw lifetimes, `#[path]` values, glob shadowing
  (`1c440ef8`); and, open at merge, the glob-through-glob budget refusal.
- **Unbounded traversal** of a module that loads its own file (`1c440ef8`),
  and **unbounded work** under bounded depth (`46f557e3`).

The independent reviewer judged the law sound as a tripwire and advised
against further hardening.

### What a name-set law would see

Method: a throwaway script, not committed, took every leaf of the 12
`pub use adapters::...;` statements in `src/lib.rs`, blanked comments and
literals in each file, and intersected the remaining identifiers with that set.

| Measure | Result |
| --- | --- |
| Names the crate root re-exports from `adapters` | 327 (32 are function names) |
| Governed files, selected by directory | 45 |
| Governed files with a hit; file-and-name pairs | 9 files; 12 pairs |
| Pairs that are the real exceptions | 10 of 10 |
| False positives | 2 pairs |
| Pairs found only in comments, which the lexer excludes | 3 pairs in 2 files |
| Governed files writing the token `adapters` in code | 0 |
| The other 88 non-adapter files: real adapter names | 0 |
| The other 88 non-adapter files: false positives | 5 pairs |

Both governed false positives are one port item: the associated type
`ContentReads::ReconstructionError` (`src/store/reads.rs:27`), also named at
`src/store/port_laws.rs:22`. The five ungoverned ones are `SegmentDigest` and
`RetentionViewCoordinates`, core-owned types that reach the crate root only
through `adapters` (`src/adapters/exports.rs:122`,
`src/adapters/retention/retention_view_collector.rs:8`).

A rename through an ungoverned module, such as
`pub(crate) use crate::RangeReadError as ReadFailure;` in `src/layout`, would
pass a name-set law: `ReadFailure` is not in the set. None exists today:
outside `adapters`, a search found no `use ... as` or alias of an adapter name,
no glob import, and no code token `adapters` except in `src/lib.rs`.

The measurement is rough: about 75 lines of Perl with a simplified lexer,
files selected by directory instead of by module tree, one run on one commit.
Its only cross-check is that it agrees with the resolver on all ten exceptions.

### What a crate boundary would move

Estimates from text searches, not from a build:

- **Sizes:** 602 files (58,941 lines) sit under `src/adapters` and 134 files
  (10,506 lines) outside it. The core crate would be the small one.
- **Core names adapter types:** the ten exceptions. The core cannot compile
  alone until #255 decides where the two read errors belong.
- **Core calls adapter-implemented methods:** `AdmittedLayout::encode_record`
  and `decode_record`, at five production sites in `src/reference`.
  `encode_record` is how the core computes a `LayoutId`.
- **Coherence:** at least four inherent `impl` blocks (six methods) and six
  `Display` or `FromStr` impls for `BlobId`, `LayoutId`, `AdmittedLayout` and
  `StorageProfileId` live under `src/adapters`. Rust forbids all ten in a
  crate that does not define the type. They are the codecs ADR-0004 moved out
  of the identity modules; they would move back or change public shape.
- **Trusted constructors:** 18 `pub(crate)` constructors outside `adapters`
  carry seven names (`from_validated`, `from_validated_parts`, `from_wire`,
  `from_hash`, `from_verified`, `from_validated_digest`,
  `from_decoded_coordinates`), and adapter files call each name. Across a
  crate boundary they must be `pub`, and an inherent `pub` method follows its
  type through a re-export to every consumer of `keep`.
- **Public paths and build:** `keep` becomes a facade that re-exports the core
  crate, so `keep::Name` paths can stay. The workspace gains a fifth member,
  and core tests that need adapters move out of the core crate.

## Decision

Open. The repository owner decides, and the choice is recorded here before merge.
A parser dependency was ruled out when the law landed and is not reopened.

## Alternatives considered

### A. Keep the resolver as a tripwire, with no further hardening

- **Catches:** plain, renamed, grouped and glob imports, `super::` and inline
  paths, and re-export chains through any module.
- **Misses:** the seven documented blind spots.
- **Refuses valid code:** the list above, in every module outside `adapters`.
- **Size and auditability:** 3,525 lines that approximate name resolution
  without namespaces or macro expansion. Seven review rounds found new forms.
- **Contributor cost:** valid Rust can be refused in any of 134 files to protect 45.
- **Work:** none now; the next change to an oversized file must split it.
- **Risk:** more edge-case findings, each reopening the hardening question.

### B. Replace it with a name-set law

Match identifier tokens in governed files against the adapter re-export set
and the token `adapters`, with the same ratcheted exception list.

- **Catches:** every adapter name written in a governed file, however it is
  imported. On today's tree that is all ten exceptions.
- **Misses:** a rename or alias made in an ungoverned module, plus all that A
  misses. Governing every module outside `adapters` would close the rename
  gap: the other 88 files name no adapter item today.
- **Refuses valid code:** governed identifiers that equal a set name (two pairs).
- **Size and auditability:** an estimated 600 to 900 lines with tests. It
  keeps a token lexer (`rust_token.rs` is 281 lines) and drops module
  loading, resolution and both work budgets. Work is linear in source bytes.
- **Contributor cost:** a collision needs a rename or a reasoned exception.
- **Work:** one implementation task, and fresh review of new code.
- **Risk:** it discards reviewed work, and 327 names is a wide net.

### C. A crate boundary

- **Catches:** every inward dependency in all 134 files, including macro
  imports and the method calls no source law sees.
- **Misses:** nothing by name; direction among core modules stays for review.
- **Refuses valid code:** none, at the coherence and constructor price above.
- **Size and auditability:** no law and no exception list to audit.
- **Contributor cost:** two crates, with visibility decided at the crate edge.
- **Work:** large and blocked on #255: the two read errors, the layout-record
  codec, ten impls and 18 trusted constructors each need a home.
- **Risk:** `pub` trusted constructors weaken the rule that public validated
  types have checked constructors, and moving codecs into the core reverses
  part of ADR-0004.

### D. B now, C reconsidered after #255

Adopt B, extended to every module outside `adapters`. Reopen C only after #255
settles the read errors and the layout codec, when its cost can be measured
against a core that could compile alone.

## Comparison

| | A. Resolver | B. Name set | C. Crate boundary | D. B, then C |
| --- | --- | --- | --- | --- |
| Catches today's 10 | Yes | Yes | Yes (they stop compiling) | Yes |
| Rename in an ungoverned module | Caught | Missed; closed by governing all modules | Caught | Closed |
| Macro imports, method calls | Missed | Missed | Caught | Missed until C |
| Valid Rust refused | Listed constructs, in all 134 files | Name collisions, governed files only (2 pairs today) | None | As B |
| Size | 3,525 lines, 20 files | 600 to 900 lines (estimate) | No law | As B |
| Auditability | Low: seven rounds of new forms | High: tokens and a set | Highest: the compiler | As B |
| Fuzz deviation | Stands | Smaller lexer; still to decide | Gone | As B |
| Work to get there | None | One task | Large; blocked on #255 | One task now |
| Main risk | Recurring findings | Collisions as names grow | Wider constructor surface | Two migrations |

## Recommendation

This is the drafter's recommendation, not the decision.

Choose D. On this tree the name-set law reports every dependency the
resolver reports, at an estimated quarter of the size or less, without
module resolution, work budgets or refusals in ungoverned code. The forms
only the resolver follows (renames, aliases and globs through other modules)
do not occur today, and governing all non-adapter modules removes the place
they could hide. That is the "boring, explicit, searchable" mechanism the
final standard asks for; the resolver is clever and has proved hard to audit.

Do not start C now. It is the only option that gives a guarantee and the
only one that would catch the `encode_record` dependency, but it cannot
compile before #255 is decided, and its cost in trusted constructors and
codec placement is a design decision of its own.

The case for A is that it is paid for, fast and reviewed. A with a hard freeze
is defensible if B's implementation and review are not worth spending now.

## Questions for the owner

1. Is discarding the reviewed resolver acceptable if the name-set law
   reproduces all ten exceptions on the day it lands?
2. Under B, should the law govern every module outside `adapters`, with
   `SegmentDigest` and `RetentionViewCoordinates` re-exported directly first?
3. For the `ContentReads::ReconstructionError` collision: rename the
   associated type, or admit a second exception class for same-name items?
4. Does a name-set law keep the no-fuzz deviation or get a fuzz target?
5. Should C stay open behind #255, or be rejected now because it forces
   trusted constructors to become `pub`?

## Consequences

None until the owner decides. The choice is then recorded here, the law's rationale
and the [content-store rationale](../architecture/content-store/rationale.md)
are updated to match, and a follow-up task is filed if the option needs work.

Not established: the law's runtime in isolation; whether ungoverned core
modules depend on adapters through trait methods such as `Display`; whether
a two-crate build passes; and the size of B beyond an estimate.
