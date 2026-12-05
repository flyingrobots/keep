# Recovery, crash matrix, and retention decision audit

<!-- markdownlint-disable MD013 -->

This page owns the verdicts for T-13.2, T-13.3, T-13.4, T-15.1 and T-15.2 from the originally checked roadmap at `1a586d83d5750083172d440f90e7b786d540ff0e`, lines 567–573 (F-13) and 632–635 (F-15). It inspects main `b1c14ced143c33c8670ddd695976ef7a901a7698` on 2026-12-04. T-13.1 is owned by the [store initialization audit](store-initialization.md).

| Task | Verdict |
| --- | --- |
| T-13.2 | Not met: `KEEP-RECOVERY-010` duplicate refusal is still bypassed by an incomplete tail (#173, open). The #171 finding is fixed. |
| T-13.3 | Met on main, with limits. |
| T-13.4 | Met on main; the version-1 initialization rows are superseded. |
| T-15.1 | Met on main. |
| T-15.2 | Met on main; one rejection sits outside the cited section. |

The original entries name only requirement identifiers, one source directory and three ADRs. They have no separate acceptance or definition-of-done fields, so the named requirement rows are the criteria. The rows now live in `docs/formats/store/catalog-protocol-requirements.md`; at the original commit they were in `docs/formats/segment-store-v1/requirements.md`.

## T-13.2 — Recovery inventory, classification, fingerprint, assessment

**Acceptance: not met.** Seven of the eight requirements have runtime tests that assert typed outcomes. `KEEP-RECOVERY-010` requires duplicate identities to remain typed refusals, and the classifier still returns a truncation for a stage that holds duplicate records followed by an incomplete tail.

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| `KEEP-RECOVERY-005`: fixed-order counts before names, entry ceiling with exact count, sorted duplicate-free inventory | `src/adapters/recovery/recovery_inventory.rs` counts four namespaces with a shrinking budget, then reads, sorts and refuses duplicates. `tests/recovery_inventory.rs::every_count_precedes_name_retention_in_fixed_namespace_order` asserts the exact call sequence and budgets. `tests/recovery_inventory/refusal_laws.rs` asserts `EntryLimit { maximum: 3, observed_at_least: 4 }`, `Changed`, `Duplicate` and the preserved `Io` source. | Met. The evidence is a port double, as the requirement's oracle states. |
| `KEEP-RECOVERY-006`: pinned directories, no link following, identity before and after scan, bounded count, raw name bytes, no mutation | `src/adapters/filesystem_recovery_inventory_tests.rs` has five laws: ordering, raw Linux bytes (Linux only), `EntryLimit { maximum: 4, observed_at_least: 5 }`, symlinked `staging` refused as `WrongKind`, and a replaced `staging` refused at `VerifyNamespace`. | Met, with limits. The limit law proves the refusal, not that counting stops at budget plus one. Replacement is injected before the read only, so the after-scan check has no separate law. "No mutation" rests on one file read back unchanged. |
| `KEEP-RECOVERY-007`: every initialized root entry required, canonical names, simultaneous stages refused, refused name moved without a copy | `tests/recovery_name_classification/refusal_laws.rs::every_initialized_root_entry_is_required` removes each of nine root entries and asserts the exact `Missing` variant. Grammar laws live in `grammar_laws.rs`. `tests/recovery_name_classification_memory.rs` asserts exactly one allocation on refusal. | Met, with limits. `simultaneous_fixed_stages_are_unrecoverable_ambiguity` covers `current.seg` with `current.cat` only; pairs with `head.next` have no law. |
| `KEEP-RECOVERY-008`: bounded zero-allocation streaming fingerprint under the recovery domain | `tests/recovery_stage_fingerprint.rs` compares against an independent framed BLAKE3 oracle. `reader_laws.rs` asserts `EvidenceOversized`, `Read { offset: 6 }` and `ReaderContract`. `tests/recovery_stage_fingerprint_memory.rs` asserts zero allocations. | Met, with limits. The oracle is exercised for the segment stage only. `oversized_metadata_refuses_before_reading` asserts a call count on a reader it never passes to production code; that assertion proves nothing. |
| `KEEP-RECOVERY-009`: pinned capability, no link following, regular files only, replacement and length drift refused | `src/adapters/filesystem_recovery_stage_tests.rs` has six laws. Replacement and length drift are injected through `fingerprint_stage_with` and assert `Replaced` and `LengthChanged { expected: 3, observed: 10 }`. | Met, with limits. The symlink law asserts only `Open { stage, .. }`, not the cause. |
| `KEEP-RECOVERY-010`: reusable, complete and exact truncation states; partial-framing corruption, complete-looking corruption, duplicates and limit excess refused | `tests/recovery_segment_classification/state_laws.rs` and `refusal_laws.rs`; `tests/recovery_partial_seal.rs` and `tests/recovery_partial_seal/framing_laws.rs`. `duplicate_reusable_records_are_never_resumable` covers duplicates with no tail only. | **Not met.** See the two findings below. The per-byte corruption sweeps accept any one of up to 13 error variants per byte, so they prove refusal, not the exact diagnostic. |
| `KEEP-RECOVERY-011`: catalog and next-head truncation versus complete bytes; corruption and oversize refused | `tests/recovery_publication_stage_classification/catalog_laws.rs` (six laws) and `next_head_laws.rs` (five laws). | Met by test structure. Bodies were not read line by line. |
| `KEEP-RECOVERY-012`: assessment admits bytes only on matching stage, length and fingerprint, then dispatches by name | `tests/recovery_stage_assessment/admission_laws.rs` (stage mismatch, length change, same-length mutation) and `assessment_laws.rs` (dispatch, and corrupt content stays refused under matching evidence). | Met by test structure. Bodies were not read line by line. |

### Earlier finding #171: fixed

The [recovery findings page](recovery-findings.md) records that a short seal with a contradictory version was classified as truncation. That is fixed. `classify_tail` in `src/adapters/recovery/recovery_segment_classifier.rs` now calls `recovery_segment_seal_framing::validate` before it returns `RecoverySegmentTruncation::Seal`, and maps a contradiction to `RecoverySegmentStageError::Seal`. `tests/recovery_partial_seal.rs` asserts the exact `SegmentSealError::UnsupportedVersion { expected: 1, observed: 2 }` at classification and at assessment, `framing_laws.rs` sweeps the fixed seal fields, and selector 5 of `fuzz/fuzz_targets/segment_format.rs` calls the classifier. [Issue #171](https://github.com/flyingrobots/keep/issues/171) closed as completed on 2026-10-03. The evidence record is `docs/testing-evidence/partial-seal-corruption.md`.

### Earlier finding #173: not fixed

The duplicate bypass is unchanged. `segment_identity_index::validate` runs only in `admit_reusable`, which is reached when no bytes remain. The partial-seal branch returns `Truncated` directly, and `classify_cursor_error` converts `RecordHeaderTruncated` and `RecordTruncated` into `Truncated` without an identity check. Two identical records followed by an incomplete tail therefore still classify as truncation, and `plan_recovery_stage_discard` accepts a truncation assessment. No test in `tests/recovery_*` combines duplicate records with a tail. [Issue #173](https://github.com/flyingrobots/keep/issues/173) is open and owns the correction. This audit did not rerun the earlier failing probe; the claim rests on the unchanged code paths.

## T-13.3 — Discard, completion, next-head finalization, segment resume

**Acceptance: met on main, with limits.** Each of `KEEP-RECOVERY-013` to `-020` has a port-level suite that asserts the exact operation order and a filesystem suite that asserts typed refusals and preserved bytes.

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| `KEEP-RECOVERY-013`: discard plans only from truncation, refuses changed evidence, synchronizes the parent, receipt after sync | `tests/recovery_stage_discard/execution_laws.rs` asserts `[Remove, Synchronize(parent)]` for each stage, `EvidenceMismatch` with no later operation, and an idempotent retry after an injected sync failure. `planning_laws.rs` refuses complete and reusable stages. | Met. Discard authority is only as sound as the truncation assessment, so #173 reaches this path. |
| `KEEP-RECOVERY-014`: filesystem discard under writer authority, no link following, revalidation before unlink | `src/adapters/filesystem_recovery_stage_discard_tests.rs` (six laws: removal and absent retry per parent, mismatch, symlink, two replacement timings, writer exclusion) and `sync_failure_laws.rs`. | Met. The symlink law asserts `Open { stage, .. }` without the cause. |
| `KEEP-RECOVERY-015`: completion plans only from complete segment or catalog, verifies an existing pool entry, orders syncs, never finalizes a head | `tests/recovery_stage_completion/execution_laws.rs`, `planning_laws.rs` (including `next_head_requires_its_dedicated_finalization_protocol`) and `retry_laws.rs` (stage-sync failure, pool-sync retry, post-removal retry). | Met by test structure. Bodies were not read line by line. |
| `KEEP-RECOVERY-016`: filesystem completion, three retry states, conflicts and replacements preserved | `src/adapters/filesystem_recovery_stage_completion_tests.rs::exact_segment_and_catalog_complete_to_durable_orphans` asserts all three outcome fields for the first run, the pool-only retry and the reappeared-stage retry. `refusal_laws.rs` and `replacement_laws.rs` cover conflict, links, absence, stale evidence and replacement. | Met, with limits. Sync ordering is observed at the port, not on the filesystem; no filesystem sync-failure law exists for completion. |
| `KEEP-RECOVERY-017`: finalization plans from a complete `head.next` and matching snapshot, generation one or exact successor, candidate sync before replace, receipt after root sync | `tests/recovery_next_head_finalization/execution_laws.rs` asserts `[Verify, SynchronizeCandidate, Replace, SynchronizeRoot]`, the already-finalized retry, and fault stops. `planning_laws.rs` has six transition laws. | Met. |
| `KEEP-RECOVERY-018`: filesystem finalization, drift, missing or reappeared candidate, links, corruption, namespace replacement | `src/adapters/filesystem_recovery_next_head_finalization_tests.rs` and its `refusal_laws.rs`, `namespace_laws.rs`, `replacement_laws.rs` and `sync_failure_laws.rs`. The root-sync failure laws assert the preserved `EIO` cause, typed outcome and display text. | Met, with limits. The fault replaces the sync capability, not a syscall. Candidate-sync failure is exercised at the port only. Some refusals match `{ .. }` payloads. |
| `KEEP-RECOVERY-019`: resume plans only from a reusable `current.seg`, re-admits the prefix, rebuilds duplicate state | `tests/recovery_segment_resume/planning_laws.rs` (five laws) and `execution_laws.rs` (append and seal without rewrite, duplicate refusal, changed bytes, storage failure). | Met by test structure. Bodies were not read line by line. |
| `KEEP-RECOVERY-020`: filesystem resume retains writer authority, refuses missing, changed, linked, replaced or drifted evidence, preserves the prefix | `src/adapters/filesystem_recovery_segment_resume_tests.rs` resumes empty and nonempty prefixes, asserts `WriterLockAcquireError::Busy` for a second writer, and decodes the sealed bytes with `AdmittedSegment::decode`. `refusal_laws.rs` has six laws. | Met. |

No process-death evidence exists for completion, finalization or resume; these suites inject faults at ports. That gap belongs to T-13.4.

## T-13.4 — Process-death crash matrix

**Acceptance: met on main; the version-1 initialization rows are superseded.** The original `KEEP-RECOVERY-021` named a 105-case model over `KEEP-CRASH-001` to `-035`. ADR-0010 (`docs/adr/0010-one-storage-format.md`) deleted version 1, and `docs/formats/store/retired-identifiers.md` moves `KEEP-CRASH-031` to `-035` to `KEEP-CRASH-081`, `-086` and `-088`. The current row names 90 cases over `KEEP-CRASH-001` to `-030`.

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| Exact before, during and after coordinates for every crash point | `xtask/src/durability_crash_case.rs::all` enumerates each point at each position. `xtask/tests/durability_crash_point_contract.rs` compares the whole vocabulary to a fixed table and asserts retired identifiers resolve to nothing. | Met. No test asserts the number 90; it follows from 30 points at three positions. The 41 initialization cases are asserted in `durability_crash_case_contract.rs`. |
| Children run the production protocol | `xtask/src/durability_crash_matrix/production_protocol.rs` dispatches by sequence to publication, recovery discard, retention, initialization and retained-catalog drivers. `production_protocol/recovery.rs` calls `execute_recovery_stage_discard`. | Met by inspection. `xtask/tests/durability_crash_production_contract.rs` is a source-text search, not runtime evidence. `publication.rs` and `segment_stage.rs` were not read line by line. |
| Deadline-bounded parent, readiness socket, process-group termination | `xtask/src/durability_crash_matrix/process.rs` binds a Unix socket, applies a 10-second deadline, keeps the stream until termination, requires death by signal, and checks the case marker. `xtask/src/bounded_process/process_group.rs` sends `SIGKILL` to the group. | Met. |
| Independent verification after restart | `restart.rs` compares the full path inventory, artifact bytes against Golden File Worldline prefixes, and hard-link device and inode. `restart/semantic.rs` uses the production classifiers and snapshot loader. `restart/stage_recovery.rs` then runs discard, completion and finalization on the residue. | Met. Recovery runs after the kill, uninterrupted. |
| Runtime execution in debug and optimized builds | `.github/workflows/ci.yml` runs `cargo xtask durability-crash-matrix` and the release form on Linux, and on default and case-sensitive APFS. `xtask/tests/durability_crash_process_contract.rs` also runs one case and the full matrix. | Met. This audit did not run the matrix. |
| ADR-0006 and ADR-0007 for the child-process boundary | `docs/adr/0006-descriptor-bound-child-working-directory.md` and `docs/adr/0007-terminal-signal-process-group-guard.md` exist and are accepted. | Met. |
| `KEEP-CRASH-031` to `-035` (version-1 initializer) | Removed. Successor boundaries `KEEP-CRASH-081` to `-091` run as the `initialization` sequence of the same harness. | Superseded by ADR-0010 and `retired-identifiers.md`. |

The matrix kills a writer only inside segment writing, catalog publication, recovery discard, retention publication, retained-catalog publication and initialization. Process death inside recovery completion and gated head finalization is reserved as `KEEP-CRASH-079` and `-080` and is not implemented; [issue #221](https://github.com/flyingrobots/keep/issues/221) owns it. Process death inside segment resume has no crash row. No issue owns this gap. Neither is named by `KEEP-RECOVERY-021`, so neither changes the verdict. The matrix does not prove host power loss or torn media writes, as the original roadmap already stated.

## T-15.1 — Decide namespaces, generations, anchors, closure, release, grace, liveness snapshots, GC, dispositions

**Named delivery: met on main.** The task is a decision record. `docs/adr/0009-retention-roots-release-and-gc-liveness.md` is accepted, indexed in `docs/adr/README.md`, and decides each named topic.

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| Namespaces | "Namespace authority": opaque caller-supplied identifier, no inheritance, one fixed maximum count, refusal above it. | Met. The ADR gives no numbers; the 4,096 ceiling is in `docs/formats/store/recovery.md` and `rationale.md`. |
| Generations | "Generation-checked transitions" and "State meanings". | Met. |
| Anchors and closure | "Roots and canonical closure": `BlobId` plus `LayoutId`, closure derived by Keep against a pinned catalog generation. | Met. |
| Release and grace | "Release and grace": release publishes a successor generation and promises no erasure; grace is an explicit anchor. | Met. |
| Liveness snapshots and GC | "Immutable liveness snapshots" and "GC execution and crash recovery". | Met. |
| Dispositions | "Recovery evidence disposition": `RecoveryDispositionReceipt` before GC may classify an orphan as unreachable. | Met. |

`xtask/tests/retention_liveness_protocol_contract.rs` checks that the ADR keeps its headings and key sentences. That is a text check on a document, which suits a decision record and proves nothing about behavior. ADR-0010 amends the "Durable namespace compatibility" section; the migration steps in that section describe code that no longer exists, and only the header line of ADR-0009 says so.

## T-15.2 — Reject Git refs, leases, reference counts, unversioned tracing, caller-supplied physical closure, and clock-based grace

**Named delivery: met on main, with one citation limit.** The task cites ADR-0009 "Alternatives considered".

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| Git refs | "Alternatives considered", "Git refs": rejected. | Met. |
| Leases | "Leases": rejected as Keep authority. | Met. |
| Reference counts | "Reference counts": rejected. | Met. |
| Unversioned tracing | "Tracing from explicit roots": accepted only with immutable versioned roots; unversioned tracing rejected. | Met. |
| Caller-supplied physical closure | "Caller-supplied physical closure": rejected. | Met. The contract test does not check this heading. |
| Clock-based grace | No heading under "Alternatives considered". The rejection is in "Release and grace" ("Keep does not implement clock-based grace") and, in part, under "Leases". | Met in the ADR, outside the cited section. |

## Execution and scope

This audit is by source inspection at `b1c14ced143c33c8670ddd695976ef7a901a7698`. It ran no tests, mutation probes, fuzz campaigns or Docker. CI on the pull request that produced this commit passed its Rust quality gates, native macOS storage, fuzz smoke and documentation integrity jobs. That shows the cited tests pass; it does not show they are sufficient.

Test bodies were read in full for inventory, name-classification refusals, fingerprinting, port-level discard execution, the partial-seal counterexample and the crash-matrix contracts. The top-level filesystem laws for completion, finalization and resume were read, with part of their refusal suites. For the remaining suites, including every planning suite, the audit read test names and assertion style only, so a "met" on those rows means a named law with typed assertions exists, not that each assertion was checked. Tests under `src/adapters/` that call `initialize_unchecked_for_repository_tasks` bypass production platform probing. One law in `tests/recovery_inventory.rs` compiles only on platforms other than Linux and macOS and so never runs in CI.

Roadmap checkboxes are not changed by this audit. T-13.2 stays unmet until #173 lands with its regressions. The `README.md` in this directory and the [recovery findings page](recovery-findings.md) predate these verdicts and still list these tasks as unaudited.

<!-- markdownlint-enable MD013 -->
