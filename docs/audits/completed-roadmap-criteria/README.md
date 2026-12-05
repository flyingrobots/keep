# Completed-roadmap audit scope

This directory continues issue #131. The criterion-by-criterion audit is in
progress; the scope manifest is not a completion verdict.

The original roadmap at commit
`1a586d83d5750083172d440f90e7b786d540ff0e` has 83 checked task entries.
The first-pass roadmap at commit
`4b9c38930f988911ab020b7c42e9221b721933af` leaves 64 checked and reopens 19.
`scope.tsv` records every original task, its original line, and its first-pass
state. Originally unchecked tasks and feature-level checkboxes are excluded.

## Status on 2026-12-04: a partial record, closed for new verdicts

This directory is landed as a dated record. It is not a finished audit, and
merging it certifies nothing beyond the verdicts it contains.

- **Recorded:** 37 of the 64 tasks that stayed checked after the first pass
  have a criterion verdict here. Each verdict holds only at the main revision
  it names, all from early October 2026.
- **Not audited, still checked (27):** T-13.2, T-13.3, T-13.4, T-15.1, T-15.2,
  T-16.1, T-16.2, T-16.3, T-16.4, T-16.5, T-17.0, T-18.0, T-18.3, T-21.3,
  T-22.1, T-22.1a, T-22.2, T-25.1, T-37.1, T-37.2, T-37.3, T-37.4, T-37.5,
  T-37.6, T-38.1, T-38.2, and T-38.3. T-13.2 has two recorded findings and no
  verdict.
- **Not accounted, reopened (19):** T-01.2, T-14.1, T-17.1, T-17.2, T-17.3,
  T-18.1, T-18.2, T-19.1, T-20.1, T-21.1, T-21.2, T-22.3, T-22.4, T-22.5,
  T-23.1, T-24.1, T-24.2, T-24.3, and T-25.2.

Main has changed under these verdicts. ADR-0010 moved Keep to one storage
format and removed version 1 and migration, and the roadmap was replaced with
one whose statuses were reconciled to main. A verdict that cites a version-1
or migration path describes code that no longer exists. Treat each verdict as
history, and recheck it against current main before relying on it.

Issue #131 stays open and owns the 46 tasks above. The
`pr-landing-evidence/107-integration` receipts beside this directory belong to
PR #107, which was closed unmerged; its salvaged parts landed separately.

The [foundation verdicts](foundations.md),
[identity-layer and chunking verdicts](identity-layers-and-chunking.md), and
[flat-layout verdicts](flat-layout.md), and
[reference-store and read verdicts](reference-store-and-reads.md), and
[conformance-oracle verdicts](conformance-oracles.md), and
[benchmark-baseline verdict](benchmark-baseline.md), and
[architecture verdicts](architecture.md), and
[immutable-segment verdicts](immutable-segments.md) cover the
first 33 remaining checked tasks. Each separates acceptance and mainline
delivery and names inspected evidence and limits. The individual verdicts
retain their inspected historical coordinates. T-06.3 has unresolved
acceptance scope. T-09.1's canonical report-admission gap was owned by
issue #142 and has since been delivered as recorded below. The historical T-10.2
forbidden-filename gap was owned by issue #144.
T-11.2 exposes writable stage authority after sealing; issue #146 owns that
correction. T-11.3 still lacks its originally named integration-test artifact;
the living-documentation correction in #69 does not fulfill that requirement.

The [catalog publication verdict](catalog-publication.md) adds T-12.2 at
main `b50dbd4cb4cee286aea1aa0352152a232197dda1`: a public repository-task
constructor bypasses production platform admission, reproduced independently
and owned by #150. T-12.3 now has a separate verdict at main `6051abb25a9fd33ae7ee0de5614514b709a4d82a`: restart examples pass, but generated independent catalog-model evidence is missing; issue #166 owns that correction. T-12.1 now has a separate functional/codecs verdict on the same main revision, with its source-text scan-cost evidence gap owned by #168. The [store initialization verdict](store-initialization.md) adds T-13.1 on that same main revision: the authority-producing path correctly propagates lock identity refusal, but its cited runtime evidence survives ignoring that refusal; issue #169 owns the acquisition-boundary evidence repair. Thirty-seven remaining checked tasks now have recorded verdicts; twenty-seven other checked tasks and nineteen reopened entries still need full accounting.

## Mainline delivery after the inspected snapshot

PR #143 delivered canonical benchmark report admission as
`b50dbd4cb4cee286aea1aa0352152a232197dda1`. The
[issue #142 receipt](https://github.com/flyingrobots/keep/issues/142#issuecomment-5946020879)
records exact-head validation, bounded parser fuzzing and forty-five
mainline task/library laws in each build mode. This resolves the identified
admission gap; it does not assert a fresh performance measurement or replace
the historical T-09.1 baseline evidence.

PR #149 delivered the two catalog evidence-anchor corrections as
`82374a995df095106aefe52f87ab3cb26184639d`. The
[current-head merge gate](https://github.com/flyingrobots/keep/pull/149#issuecomment-5946195690)
records the corrected independent review, green required hosted checks and
fresh Docker execution of the two ordering and sixteen publication fixture
laws in both modes on the byte-identical target runtime. Issue #148 is
closed. These documentation corrections neither resolve T-12.2's platform
admission bypass nor close #150.

PR #135 delivered the T-06.4 capacity-bounded reference-store memory contract
as `07bf0b8f4315305e248e1628b339243e5e59ee0b`. The
[issue #74 receipt](https://github.com/flyingrobots/keep/issues/74#issuecomment-5945001183)
records exact-head validation and debug/release mainline allocation laws.
This does not claim constant total memory or a successful four-GiB ingestion.

PR #145 delivered forbidden Rust source-filename enforcement as
`88f35c417abeb62ef72c65b3a1904151cc2e3ee9`. The
[issue #144 receipt](https://github.com/flyingrobots/keep/issues/144#issuecomment-5944930436)
records mainline debug/release policy laws and exact-head validation.

PR #134 delivered single authentication per selected layout occurrence as
`8d902516e682361882bc5c9902de296ce5c9de85`. The
[issue #71 receipt](https://github.com/flyingrobots/keep/issues/71#issuecomment-5945833591)
records debug/release mainline authentication and accounting laws. T-06.3's
immediate-output criterion remains unmet; issue #71 stays open. No original
criterion or checkbox has been changed.

PR #136 delivered current v1 format documentation as
`99551ece786d47ef62ecff785a2e24261a911e85`. Its corrected ledger names the
actual filesystem unit laws. T-11.3's original named
`tests/segment_filesystem_stage.rs` integration target remains absent, so
closing #69 does not close this remaining audit gap. Executable
[issue #147](https://github.com/flyingrobots/keep/issues/147) owns the named
public integration target and its mainline evidence under the #131 audit.

Validation now uses separate Docker build directories per source clone.
A shared target directory reused a stale test binary across clones; those
earlier runs do not establish source-specific validation. Fresh isolated
debug/release keep suites, formatting, workspace Clippy, and source policy
passed for main and the inspected PR #134/#135 implementations.

Task identifiers can have an alphabetic suffix: `T-22.1a` is a distinct
originally completed task. Counting only numeric identifiers incorrectly
produces 82 original and 63 remaining entries.

Original acceptance criteria and definitions of done remain binding. The
reviewed implementation and its integration into `main` require separate
verdicts. Existing follow-ups for reopened entries remain owned by the
[tracking container](https://github.com/flyingrobots/keep/issues/132).

The [recovery findings in progress](recovery-findings.md) record a reproduced T-13.2 partial-seal contradiction that reaches a discard plan, owned by #171. This does not complete T-13.2's remaining criterion review or change the recorded verdict totals.
