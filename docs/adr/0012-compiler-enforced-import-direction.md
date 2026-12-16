# ADR-0012: Compiler-Enforced Import Direction

- Status: Accepted
- Date: 2026-12-05
- Owners: Keep architecture and repository tooling
- Related issue: [#251](https://github.com/flyingrobots/keep/issues/251);
  interacts with [#255](https://github.com/flyingrobots/keep/issues/255),
  [#236](https://github.com/flyingrobots/keep/issues/236) and pull request
  [#253](https://github.com/flyingrobots/keep/pull/253)
- Depends on: [ADR-0004](0004-hexagonal-boundary-architecture.md),
  [ADR-0011](0011-reference-store-is-an-adapter.md)

## Context

[ADR-0004](0004-hexagonal-boundary-architecture.md) requires dependencies to
point inward. When #251 was decided, `cargo xtask source-structure-check`
held four modules to that rule with a hand-written Rust lexer and name
resolver, because `xtask` has no parser dependency. It holds three since pull
request [#298](https://github.com/flyingrobots/keep/pull/298) stopped
governing `src/reference`, where the reference store then lived, as ADR-0011
decided. Its
[rationale](../../xtask/src/source_structure/rationale.md) calls it "a
tripwire, not a proof". #251 asked what the long-term mechanism should be.

The measurements below come from the proposed record. They were taken on
commit `a8d47164`, the tip of pull request #253, which is now on hold. That
tree had 10 exceptions. `main` at `3a9e1b87`, the tree the decision was made
from, had 13, and its resolver was 3,530 lines. #298 has since retired all
13, and at `ff4164b0` the resolver is 21 files and 3,594 lines.

**The resolver.** 20 files and 3,525 lines: 11 production files (2,240
lines) and 9 test files (1,285 lines, 99 tests). Three files are past the
300-line review threshold. It documents seven blind spots, "not claimed to be
complete", and refuses several forms of valid Rust in any module outside
`adapters`. Five independent review rounds and two review-bot rounds each
found new forms: silent passes, one regression, valid Rust refused, and
unbounded traversal. It has no fuzz target and no property test, a deviation
accepted on PR #239.

**The name-set prototype.** A throwaway script, not committed, took every
name the crate root re-exports from `adapters` and intersected it with the
identifiers in each governed file, comments and literals blanked.

| Measure | Result |
| --- | --- |
| Names the crate root re-exports from `adapters` | 327 |
| Governed files, selected by directory | 45 |
| Governed files with a hit; file-and-name pairs | 9 files; 12 pairs |
| Pairs that are the real exceptions | 10 of 10 |
| False positives in governed files | 2 pairs |
| The other 88 non-adapter files: real adapter names | 0 |
| The other 88 non-adapter files: false positives | 5 pairs |

Both governed false positives are one port item, the associated type
`ContentReads::ReconstructionError` (`src/store/reads.rs`), also named in
`src/store/port_laws.rs`. A rename made in an ungoverned module would pass a
name-set law; none exists today.

The measurement is rough: about 75 lines of Perl with a simplified lexer,
files selected by directory instead of by module tree, one run on one commit.
Its only cross-check is agreement with the resolver on those ten exceptions.
The size of a real name-set law, 600 to 900 lines with tests, is an estimate.

**The crate boundary.** Estimates from text searches, not from a build: 602
files sit under `src/adapters` and 134 outside. At least ten inherent or
`Display` and `FromStr` impls on core types live under `src/adapters`, which
Rust forbids across a crate boundary. 18 `pub(crate)` trusted constructors
outside `adapters` are called from adapter files; a naive split would make
them `pub`.

Those figures predate pull request
[#306](https://github.com/flyingrobots/keep/pull/306) (#289), which moved
the reference store from `src/reference` to `src/adapters/reference`; they
were not taken again. As a descendant of `adapters`, the reference store's
code can now name items the other adapters keep private to that layer,
including trusted constructors and `calculate_layout_id`. It uses none, and
only review stops a later change from using one. The module documentation of
`src/adapters/reference/mod.rs` records this.

## Decision

**A name-set law is the interim mechanism. Compiler-enforced crate boundaries
are the destination.** The size reduction is compelling, but the name-set
implementation is only a prototype measured against one repository state,
and its size and the crate-split costs are estimates. So the replacement
earns its place through the acceptance gate below, and the crate boundary
proceeds only on the conditions below.

### Answers to the five questions

| Question | Ruling |
| --- | --- |
| Discard the reviewed resolver if the name-set law reproduces all ten exceptions? | Conditionally yes. Matching today's violations alone is insufficient. |
| Govern every module outside `adapters`? | Yes, excluding explicitly designated composition roots and test harnesses where justified. |
| Rename the associated type or add another exception class? | Prefer renaming. Do not break public APIs merely to satisfy a checker. |
| Keep the no-fuzz deviation? | No. Introduce targeted fuzzing of the source-analysis mechanism. |
| Keep the crate boundary open? | Yes, but reject any implementation that weakens trusted constructor visibility. |

### Acceptance gate for the replacement

"The name-set law discovers all ten existing exceptions" is rejected as an
acceptance criterion. It shows equivalence over one input, not equivalence of
enforcement. After #255 lands those violations disappear, so without
preserved negative fixtures the replacement would be tested against a
repository with no known violations.

The replacement MUST be tested against deliberately adversarial fixtures
covering:

- forbidden direct imports;
- renamed imports;
- re-exports;
- glob imports;
- nested modules;
- fully qualified paths;
- macro-generated references;
- conditional compilation;
- associated type collisions;
- newly introduced modules.

For each case, record one of three outcomes: the mechanism **detects** it,
**conservatively refuses** it, or **cannot enforce** it. Capture the existing
resolver's supported detection behaviour before the resolver is removed. Any
regression in enforcement needs explicit justification; weaker coverage is
never accepted silently.

### Requirements

- MUST preserve the existing negative test corpus.
- MUST establish detection behaviour against adversarial fixtures.
- MUST identify and document enforcement blind spots.
- MUST govern newly introduced modules by default.
- MUST fail closed on malformed or unsupported source constructs where
  architectural classification cannot be established.
- MUST fuzz the lexer or parser and exercise detection properties through
  generated fixtures.
- MUST keep the existing resolver operational until its replacement passes
  the acceptance gate.
- SHOULD freeze feature development on the existing resolver.
- SHOULD keep the new mechanism narrowly focused on architectural dependency
  enforcement.
- SHOULD report violations with source locations and actionable diagnostics.
- COULD retain the old resolver temporarily for differential testing.
- DON'T build another general-purpose Rust compiler inside Keep.
- DON'T introduce broad name-based allowlists to silence false positives.
- DON'T confuse the absence of detected violations with proof that no
  violations exist.

### Fallback

If the name-set implementation cannot satisfy these requirements
economically, retain the reviewed resolver under a hard freeze and prioritise
investigating the crate boundary instead.

### Trusted constructors

This constraint is non-negotiable. Trusted constructors stay inside the crate
that owns the corresponding invariants. External callers go through checked
constructors, validated conversions, or narrowly scoped capabilities whose
values cannot be forged. Needing to make 18 crate-private trusted
constructors public is a reason to find a better crate boundary, not a reason
to abandon crate-based enforcement. Architectural separation at the expense
of invariant protection is rejected: never weaken one invariant to make
another invariant easier to enforce.

A bounded feasibility spike is authorized after #255:

1. Inventory the 18 constructors and the invariant each protects.
2. Determine the minimum viable crate partition.
3. Prototype the hardest constructor-visibility case first.
4. Demonstrate forbidden dependencies and unchecked construction failing at
   compile time.
5. Verify public API compatibility.
6. Record actual migration costs before the full split is authorized.

## Alternatives considered

- **A. Keep the resolver as the long-term mechanism.** Rejected: it is
  thousands of lines maintaining a custom approximation of a law the Rust
  compiler could enforce, and each review round found new forms. It survives
  only as the frozen incumbent and as the fallback above.
- **B. A name-set law as the long-term mechanism.** Rejected as a
  destination: it is a prototype measured on one commit, and no source law
  sees macro-generated imports or adapter-implemented method calls.
- **C. A crate boundary now.** Rejected for now: its costs are estimates, and
  the form examined would make trusted constructors `pub`. The full split is
  authorized only after the spike records actual costs.
- **A parser dependency in `xtask`.** Ruled out when the law landed and not
  reopened.

## Consequences

- The existing resolver is frozen: no feature development. It keeps running
  in `cargo xtask source-structure-check` until its replacement passes the
  acceptance gate.
- The no-fuzz deviation accepted on PR #239 is withdrawn for the replacement.
- The negative test corpus and the adversarial fixtures outlive whichever
  mechanism they are run against.
- Renaming `ContentReads::ReconstructionError` is preferred if the rename is
  API-compatible and semantically justified.
- No code changes with this record. The replacement, the fixtures and the
  spike are separate tasks.
- The fixtures have landed. Pull request
  [#299](https://github.com/flyingrobots/keep/pull/299) (#284) added the
  [architecture zoo](../../conformance/architecture-zoo/v1/README.md): 104
  fixture trees that cover the ten categories of the acceptance gate and
  carry the resolver's existing negative tests. It records the outcome the
  resolver earns for each, so that behaviour is captured before the resolver
  is removed. The columns for the name-set law and the crate boundary are
  not yet run (#288).

## Not yet established

- The decision was made from the decision reports, not from an inspection of
  diffs or a crate-split prototype.
- The name-set law's real size, its blind spots, and whether it can meet the
  gate economically.
- Which modules are designated composition roots or test harnesses. How the
  law treats `src/reference` between ADR-0011 and its relocation under
  `src/adapters` was open when this record was written. #298 settled it:
  the law stopped governing the module, and until the relocation a governed
  module that named a reference-store item was a review obligation. The
  relocation landed in #306 (#289), and the law now refuses such a module.
- Whether a two-crate build passes, the minimum crate partition, and the
  migration cost. The 18-constructor and ten-impl counts come from text
  searches. The
  [layout identity derivation map](../architecture/layout-identity-derivation.md)
  has since repeated the search for the `impl` blocks and found the same
  ten.
- Whether ungoverned core modules depend on adapters through trait methods
  such as `Display`.
- The prototype's figures on `main`. The exception list there held 13 when
  this record was written and holds none since #298, so `main` no longer has
  a known violation for the prototype to reproduce.
