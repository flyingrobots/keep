# Reopened roadmap tasks: accounting on current main

<!-- markdownlint-disable MD013 -->

This page owns the accounting of the 19 roadmap tasks that the first-pass audit reopened. For each task it records why the first pass reopened it, which GitHub issue owns the correction, what is on `main` today, and whether the current `ROADMAP.md` agrees. It is dated 2026-12-04.

- Original roadmap: commit `1a586d83d5750083172d440f90e7b786d540ff0e` (83 checked tasks).
- First-pass roadmap and its audit record (`docs/audits/completed-roadmap-2026-09-30.md`, readable only at that commit): `4b9c38930f988911ab020b7c42e9221b721933af`.
- Inspected `main`: `b1c14ced143c33c8670ddd695976ef7a901a7698`.

Result: 3 tasks are delivered on `main`, 6 are partly delivered, 5 are not on `main`, 4 are superseded by [ADR-0010](../../adr/0010-one-storage-format.md), and 1 is outside this repository. The current roadmap disagrees with `main` for 7 tasks; each disagreement is listed in [Roadmap disagreements](#roadmap-disagreements).

## Summary

The states are: *delivered on main*, *partly delivered*, *not on main* (the implementation never landed), *superseded* (the subject was deliberately removed), and *outside this repository*. Issue states are as GitHub reported them on 2026-12-04.

| Task | Why reopened | Owner | State on main |
| --- | --- | --- | --- |
| T-01.2 | Remaining string-created refusals were not audited | [#110](https://github.com/flyingrobots/keep/issues/110) open | Partly delivered |
| T-14.1 | Definition of done required #69 closed; it was open | [#69](https://github.com/flyingrobots/keep/issues/69) closed | Superseded |
| T-17.1 | Definition of done required #97 closed; it was open | [#97](https://github.com/flyingrobots/keep/issues/97) closed | Superseded |
| T-17.2 | `KEEP-MIGRATION-005` was still In progress | [#111](https://github.com/flyingrobots/keep/issues/111) closed, [#108](https://github.com/flyingrobots/keep/issues/108) open | Superseded |
| T-17.3 | `KEEP-MIGRATION-008` was still In progress | [#112](https://github.com/flyingrobots/keep/issues/112) closed, [#108](https://github.com/flyingrobots/keep/issues/108) open | Superseded |
| T-18.1 | Definition of done required PR #99 merged; it was open | PR #99 merged; [#155](https://github.com/flyingrobots/keep/issues/155) open | Partly delivered |
| T-18.2 | Stale ledger row; PR #99 unmerged | PR #99 merged; no open issue found for the ledger rows | Partly delivered |
| T-19.1 | Process laws missing; PR #99 unmerged | [#113](https://github.com/flyingrobots/keep/issues/113) closed | Delivered on main |
| T-20.1 | Expanded model existed only locally; PR #99 unmerged | [#128](https://github.com/flyingrobots/keep/issues/128) closed | Delivered on main |
| T-21.1 | Durable report interfaces and depths (`KEEP-VERIFY-006`) were planned | [#114](https://github.com/flyingrobots/keep/issues/114) closed, [#20](https://github.com/flyingrobots/keep/issues/20) open | Partly delivered |
| T-21.2 | Decoder mutation evidence did not go through the report interface | [#115](https://github.com/flyingrobots/keep/issues/115) open, [#20](https://github.com/flyingrobots/keep/issues/20) open | Not on main |
| T-22.3 | Compaction benchmarks and process-death evidence missing | [#116](https://github.com/flyingrobots/keep/issues/116), [#117](https://github.com/flyingrobots/keep/issues/117), [#21](https://github.com/flyingrobots/keep/issues/21), all open | Not on main |
| T-22.4 | 65,536-candidate stress evidence missing | [#118](https://github.com/flyingrobots/keep/issues/118) open, [#21](https://github.com/flyingrobots/keep/issues/21) open | Not on main |
| T-22.5 | Disposition process-death evidence missing | [#119](https://github.com/flyingrobots/keep/issues/119) open, [#21](https://github.com/flyingrobots/keep/issues/21) open | Not on main |
| T-23.1 | Durable Worldline restart and range witnesses missing | [#109](https://github.com/flyingrobots/keep/issues/109) open | Delivered on main |
| T-24.1 | Ingestion laws and Worldline not run through both adapters | [#120](https://github.com/flyingrobots/keep/issues/120) open, [#82](https://github.com/flyingrobots/keep/issues/82) open | Partly delivered |
| T-24.2 | Rollover, stress, soak, crash, benchmark and Worldline evidence missing | [#120](https://github.com/flyingrobots/keep/issues/120)–[#124](https://github.com/flyingrobots/keep/issues/124), [#129](https://github.com/flyingrobots/keep/issues/129), [#82](https://github.com/flyingrobots/keep/issues/82), all open | Not on main |
| T-24.3 | CPU advantage not shown; Worldline copy evidence missing | [#126](https://github.com/flyingrobots/keep/issues/126) open, [#72](https://github.com/flyingrobots/keep/issues/72) open | Partly delivered |
| T-25.2 | Echo #722 open; production replacement not approved | [echo#722](https://github.com/flyingrobots/echo/issues/722) open | Outside this repository |

The reopening reasons come from the "Known acceptance and definition-of-done failures" table of the first-pass audit record. The first-pass roadmap changed only the checkbox of each entry; it did not restate the reason in the task text. The owners come from the body of the tracking container [#132](https://github.com/flyingrobots/keep/issues/132) (open).

## T-01.2 — Make every refusal a typed value

**Owner.** [#110](https://github.com/flyingrobots/keep/issues/110), open. The correction landed through PR #191 (merged), recorded in [Preserve typed storage refusals](../../adr/preserve-typed-storage-refusals.md).

**On main: partly delivered.**

- Present: `FilesystemOperationRefusal` (`src/adapters/filesystem_operation_refusal.rs`), `ReaderFenceRefusal` (`src/adapters/reader_fence_refusal.rs`), and `RetentionCurrentStateRefusal::{CommittedNamespaceRead, PredecessorRootRefused}` (constructed in `src/adapters/retention/filesystem_retention_current.rs`). `Cargo.toml` denies `unwrap_used`, `expect_used` and `panic`.
- Runtime downcast laws: `a_replaced_pinned_recovery_namespace_refuses_with_both_identities` and `recovery_counts_above_the_protocol_maximum_refuse_with_both_bounds` (`src/adapters/filesystem_operation_refusal_tests.rs`); `a_nonempty_reader_lock_refuses_with_both_observed_lengths` (`src/adapters/retention/reader_fence_tests.rs`); `an_unopenable_selected_namespace_retains_its_original_cause` (`src/adapters/retention/filesystem_retention_refusal_source_tests.rs`).
- Not there: refusals still built from message strings in `src/adapters/sync_capable_directory.rs` (line 20), `src/adapters/observed_segment_stage.rs` (lines 29 and 36), `src/adapters/filesystem_recovery_stage_materialization.rs` (lines 73, 191, 221, 242, 251) and `src/adapters/filesystem_store_namespace.rs` (line 158). The decision record's 2026-12-04 amendment also says the platform profile refusal is still a message. The universal requirement is therefore not met.

**Roadmap.** Unchecked, which agrees. Its text is stale: it says the corrections are "not on `main`" and exist only on the archived #107 branch. It also lists `tests/typed_refusal_source_contract.rs`; that file is not on `main`, and the decision record rejects source-text tests as evidence.

## T-14.1 — Reconcile every v1 page with main

**Owner.** [#69](https://github.com/flyingrobots/keep/issues/69), closed 2026-10-02 by PR #136 (merged).

**On main: superseded.** The directory `docs/formats/segment-store-v1/` no longer exists. ADR-0010 consolidated the documentation into one page set under `docs/formats/store/`, landed by PR #204 inside PR #220. The outcome of the reconciliation survives as an absence law over the consolidated pages: `living_v1_pages_no_longer_assign_shipped_recovery_to_a_future_issue` in `xtask/tests/segment_store_implementation_documentation.rs`, which reads `docs/formats/store/README.md`, `publication.md`, `stage-recovery.md` and `catalog-protocol-requirements.md`. No entry for T-14.1 was found in [the retirement ledger](../../formats/store/retired-identifiers.md); that ledger tracks requirement and crash identifiers, not roadmap tasks.

**Roadmap.** Checked, with the F-14 status "Done". The reopening reason is resolved, but the text still describes `docs/formats/segment-store-v1/` pages as current. Disagreement: the task's subject was removed.

## T-17.1 — Restart-stable root identity coordinate

**Owner.** [#97](https://github.com/flyingrobots/keep/issues/97), closed 2026-10-02 by PR #137 (merged).

**On main: superseded.** ADR-0010 retires the persisted root-identity binding. `docs/formats/store/recovery.md`, section "Root identity across restart", now states that the binding lived in `migration.intent`, which no longer exists, and that nothing replaces it. The retirement ledger records the retired requirement under `KEEP-MIGRATION-003` and `-004`. A search of `src`, `tests` and `xtask` found no `require_root_identity`, `RootIdentityChanged`, `VersionTwoAdmission` or `filesystem_version_two_admission_tests`.

**Roadmap.** Checked, and the F-17 status reads "Done" and describes migration as the only entry into a version-2 store. Disagreement: neither the task entry nor the status mentions ADR-0010, and the cited remount law is not on `main`.

## T-17.2 — Partial-prefix migration recovery

**Owner.** [#111](https://github.com/flyingrobots/keep/issues/111), closed 2026-10-03 by PR #161; the original requirement stays with [#108](https://github.com/flyingrobots/keep/issues/108), which is still open.

**On main: superseded.** No `store_migration` module, `migration.intent` reference or migration authority was found in `src`, `tests`, `xtask` or `conformance`. The retirement ledger records `KEEP-MIGRATION-004` as "Prefix continuation moved to `KEEP-INITIALIZATION-002`" and `KEEP-MIGRATION-005` as moved to the same requirement. The successor code is `src/adapters/store_initialization/`; this audit did not assess it against T-17.2's criteria, because those criteria describe migration.

**Roadmap.** Checked. Disagreement: the entry names `FilesystemStoreMigrationAuthority::reopen_for_recovery`, which is not on `main`. Issue #108 is open although its subject was removed.

## T-17.3 — Migration crash matrix KEEP-CRASH-053 to -073

**Owner.** [#112](https://github.com/flyingrobots/keep/issues/112), closed 2026-10-03 by PR #162; [#108](https://github.com/flyingrobots/keep/issues/108), open.

**On main: superseded.** The retirement ledger retires all 21 identifiers `KEEP-CRASH-053` to `-073`: twelve disappeared, one was folded, and eight moved to initialization identifiers between `KEEP-CRASH-082` and `-090`. `KEEP-MIGRATION-007` moved to `KEEP-INITIALIZATION-004`, and `KEEP-MIGRATION-008` disappeared with version-1 admission. `conformance/segment-store/v2/transitions.tsv` now lists `KEEP-CRASH-081` to `-091`, and the crash harness has no `migration` sequence (`xtask/src/durability_crash_point.rs` names `retention` and `initialization`; `xtask/tests/durability_crash_case_contract.rs` has `the_initialization_sequence_runs_its_documented_forty_one_cases`).

**Roadmap.** Checked. Disagreement: it describes a 68-case `--sequence migration` run and a ledger of rows 053 to 073, neither of which is on `main`.

## T-18.1 — Retention publication recovery

**Owner.** The integration gate was PR #99, merged 2026-10-02. Automatic disposition of incomplete stages is deferred to [#155](https://github.com/flyingrobots/keep/issues/155), open.

**On main: partly delivered.**

- Present: `recover` and `recover_with_catalog_policy` in `src/adapters/retention/filesystem_retention_recovery_policy.rs`, with the planner and executor in `recovery_planner.rs` and `recovery_execution.rs`. Laws: `every_initial_publication_prefix_recovers_to_its_documented_state` and `successor_prefixes_recover_against_the_published_generation` (`filesystem_retention_recovery_prefix_tests.rs`); `a_refused_step_stops_execution_and_names_the_completed_prefix` (`recovery_execution_tests.rs`).
- Narrowed: the original acceptance says each mid-write truncation "recovers in-process". On `main` a truncated stage is preserved and refused: `a_crash_during_each_stage_write_requires_disposition_without_effects` and `incomplete_stages_block_direct_and_publication_recovery_without_effects` (`filesystem_retention_incomplete_disposition_tests.rs`). The ledger row `KEEP-RETENTION-007` in `docs/formats/store/requirements.md` reads "Implemented under the bounded scope merged in #99".

**Roadmap.** Checked, citing the bounded scope and #155. The facts agree. The checkbox is a judgment: one original acceptance clause is deliberately replaced by a typed refusal until #155.

## T-18.2 — Retention crash matrix KEEP-CRASH-036 to -052

**Owner.** PR #99 (merged). The ledger row names #19, which GitHub reports closed on 2026-09-08. No open issue that owns the remaining ledger work was found.

**On main: partly delivered.**

- Present: the `retention` sequence in `xtask/src/durability_crash_point.rs` ("Retention publication, `KEEP-CRASH-036` through `052`"), its child in `xtask/src/durability_crash_matrix/production_protocol/retention.rs`, and the crash-point table for all 17 identifiers in `docs/formats/store/retention-recovery.md`.
- Not there: `KEEP-RETENTION-006` in `docs/formats/store/requirements.md` still reads "In progress in #19" with "crash injection remains". Neither `conformance/segment-store/v1/transitions.tsv` (rows 001 to 030) nor `v2/transitions.tsv` (rows 081 to 091) has rows 036 to 052. This audit did not count the 51 cases or run the matrix.

**Roadmap.** Unchecked and "Partial", which agrees. One detail is stale: it says the version-2 ledger "lists only rows 053 to 073"; it now lists 081 to 091.

## T-19.1 — ReaderFence, collect_retention_view, FilesystemRetentionSnapshot

**Owner.** [#113](https://github.com/flyingrobots/keep/issues/113), closed 2026-10-03 by PR #160; PR #99 merged.

**On main: delivered.** `ReaderFence` (`src/adapters/retention/reader_fence.rs`), `collect_retention_view` (`retention_view_collector.rs`) and `FilesystemRetentionSnapshot` (`filesystem_retention_snapshot.rs`). Collector laws in `retention_view_collector_tests.rs`: `a_publication_between_reads_discards_the_superseded_view` and `a_store_that_never_settles_exhausts_the_limit`. The process laws the first pass found missing are in `tests/reader_fence_process.rs`: `reader_death_releases_collection_without_replacing_the_fence` and `collection_excludes_a_new_snapshot_until_release`.

**Roadmap.** Checked; agrees.

## T-20.1 — 343 three-operation sequences against the model

**Owner.** [#128](https://github.com/flyingrobots/keep/issues/128), closed 2026-10-03 by PR #159; PR #99 merged.

**On main: delivered.** Seven tests in `src/adapters/retention/retention_model_tests.rs`, one per first operation, for example `sequences_starting_with_release_agree_with_the_model` and `sequences_starting_with_restore_agree_with_the_model`. The source contract is `the_retention_core_admits_no_identity_path_clock_or_policy` in `tests/retention_core_architecture_contract.rs`. The ledger row `KEEP-RETENTION-010` reads "Implemented; release/restore model coverage added for #128" and states 343 histories. This audit did not recount the histories or rerun the wrong-planner probe that the acceptance criterion requires; the recorded evidence is `docs/testing-evidence/retention-release-restore-model.md`.

**Roadmap.** Checked; agrees.

## T-21.1 — Verification policy and report types

**Owner.** [#114](https://github.com/flyingrobots/keep/issues/114), closed 2026-10-03 by PR #165; the feature owner [#20](https://github.com/flyingrobots/keep/issues/20) is open.

**On main: partly delivered.**

- Present: `VerificationDepth`, `VerificationReport`, `VerifiedSubject`, `VerificationRefusal` and `VerificationSubject` in `src/verification/`. Durable laws: `raw_segment_reports_are_only_issued_after_complete_admission` (`tests/verification_ingress.rs`) and `exhausted_collection_reports_exact_conflicting_candidates` (`tests/verification_view.rs`). `KEEP-VERIFY-006` reads "Implemented on main through #165" in `docs/invariants/verification/requirements.md`. This resolves the first-pass reason.
- Not there: `ReferenceStore::verify` and `tests/verification_report.rs`, both named by the original entry, were not found. The salvage ledger defers the reference-view report. `VerificationDepth::SnapshotBinding` exists but is refused as unsupported (`unsupported_retention_requests_refuse_before_missing_evidence`).
- Not checked: the compile-time law that a report at one depth cannot be converted to a deeper one.

**Roadmap.** Checked, and the entry itself lists both missing parts. The facts agree; the checkbox is a judgment that the missing parts are outside the task.

## T-21.2 — Permanent corruption matrix

**Owner.** [#115](https://github.com/flyingrobots/keep/issues/115) and [#20](https://github.com/flyingrobots/keep/issues/20), both open.

**On main: not on main.** `conformance/segment-store/v1/` and `v2/` contain no `mutations.tsv`, and `tests/segment_store_mutations.rs` does not exist. `conformance/golden-file-worldline/v1/capabilities.tsv` keeps `keep.verification.precise-refusal/v1` at `declared-future`. Related but different evidence exists: `tests/verification_corruption/` and the GC codec laws in `tests/gc_retirement_intent/mutation_laws.rs`. Neither is the per-field ledger, and neither asserts through verification reports.

**Roadmap.** Unchecked and "Planned on `main`"; agrees.

## T-22.3 — Identity-preserving compaction

**Owner.** [#116](https://github.com/flyingrobots/keep/issues/116), [#117](https://github.com/flyingrobots/keep/issues/117) and [#21](https://github.com/flyingrobots/keep/issues/21), all open.

**On main: not on main.** No `observe_compaction`, `plan_compaction`, `FilesystemCompactionAuthority` or `recover_compaction` was found, and there is no `src/adapters/compaction/`. The Worldline capability `keep.compaction.identity-stable/v1` is `declared-future`. The salvage ledger defers compaction behind GC planning.

**Roadmap.** Unchecked, "not on `main`"; agrees.

## T-22.4 — GC execution, retirement and recovery

**Owner.** [#118](https://github.com/flyingrobots/keep/issues/118) and [#21](https://github.com/flyingrobots/keep/issues/21), both open.

**On main: not on main.** No `FilesystemGcAuthority`, `GcExecutionPhase`, `plan_gc`, `plan_gc_recovery` or `GcResidue` was found, and the crash harness has no `gc` sequence. What PR #195 (merged) put on `main` is the retirement intent and receipt codecs only (`src/adapters/gc/`, `tests/gc_retirement_intent.rs`, `tests/gc_retirement_receipt.rs`); those belong to T-22.1, not to this task. `KEEP-GC-002` reads "Planned in #21".

**Roadmap.** Unchecked, "not on `main`"; agrees for the task. The F-22 status is stale where it says "Nothing in this feature is on `main`" and that the codec salvage "is in progress".

## T-22.5 — Explicit orphan disposition

**Owner.** [#119](https://github.com/flyingrobots/keep/issues/119) and [#21](https://github.com/flyingrobots/keep/issues/21), both open.

**On main: not on main.** No `dispose` function and no `src/adapters/retention/disposition_*.rs` files were found. The only disposition code is the reserved `recovery/dispositions` directory created by `src/adapters/store_initialization/initialization_phase.rs`. The salvage ledger defers disposition behind a format decision on `definition.tsv`.

**Roadmap.** Unchecked, "not on `main`"; agrees.

## T-23.1 — DurableStore read surface over a fenced snapshot

**Owner.** [#109](https://github.com/flyingrobots/keep/issues/109), still open although PR #164 (merged 2026-10-03) carries its number.

**On main: delivered.** `DurableStore` (`src/adapters/durable/store.rs`), `DurableSnapshot` (`snapshot.rs`), `DurableView` (`view.rs`) and the receipts (`receipt.rs`). The witnesses the first pass found missing are in `tests/golden_file_worldline/durable_assertions.rs`: `reopened_durable_views_reconstruct_every_worldline_identity` and `durable_worldline_ranges_match_source_slices_after_reopen`. Fence and pinning laws: `durable_snapshot_holds_the_collector_fence_until_drop` and `a_pinned_read_keeps_its_retained_view_after_release_publication` (`src/adapters/retention/durable_view_law_tests.rs`). `KEEP-RECONSTRUCT-009` and `-010` read Implemented in `docs/invariants/authenticated-reconstruction/requirements.md`. Not checked: that every `ReferenceStore` read law has a durable twin.

**Roadmap.** Checked; agrees. One sentence is stale: it says the Worldline tests publish "through production version-1 authority, migrate, and retain". Migration is gone, and `tests/golden_file_worldline/durable_fixture.rs` contains no migration reference. The open state of #109 disagrees with both.

## T-24.1 — Backend-neutral ingestion contract

**Owner.** [#120](https://github.com/flyingrobots/keep/issues/120) and [#82](https://github.com/flyingrobots/keep/issues/82), both open. The port landed through PR #192 (merged).

**On main: partly delivered.**

- Present: the `store` port in `src/store/` (`ContentReads`, `ContentStaging`, `StagedContent`, `CommitReceipt`, `StagingLimits`, `StagedByteLimit`). `ReferenceStore` implements both halves (`src/reference/port.rs`) and `DurableSnapshot` the read half (`src/adapters/durable/port.rs`). Laws: `the_reference_backend_round_trips_through_the_port` and `staging_refuses_the_byte_limit_before_anything_is_visible` (`tests/content_store_port.rs`); `a_durable_snapshot_satisfies_the_generic_read_laws_through_the_port` (`src/adapters/retention/durable_port_law_tests.rs`).
- Not there: no durable type implements `ContentStaging`, because the durable writer (T-24.2) is not on `main`. The acceptance criterion "one integration test suite runs against both backends" therefore holds for reads only. No Worldline run through the port was found.

**Roadmap.** Unchecked, which agrees. Disagreement in the text: it says "Not on `main`; salvage in progress", and the F-24 status says "Nothing in this feature is on `main`". The port is on `main`.

## T-24.2 — Durable staged ingestion with deduplication

**Owner.** [#120](https://github.com/flyingrobots/keep/issues/120), [#121](https://github.com/flyingrobots/keep/issues/121), [#122](https://github.com/flyingrobots/keep/issues/122), [#123](https://github.com/flyingrobots/keep/issues/123), [#124](https://github.com/flyingrobots/keep/issues/124), [#129](https://github.com/flyingrobots/keep/issues/129) and [#82](https://github.com/flyingrobots/keep/issues/82), all open.

**On main: not on main.** No `DurableWriter`, `DurableStagedBlob`, `DurableIngestionReceipt` or `recover_durable_ingestion` was found, and `src/adapters/durable/` has no writer module. The crate documentation in `src/lib.rs` still describes durable ingestion as unimplemented. The salvage ledger names [#125](https://github.com/flyingrobots/keep/issues/125) as the blocker; GitHub reports #125 closed on 2026-12-05 (UTC), so that blocker may be cleared. This audit did not verify the retained-closure gate itself.

**Roadmap.** Unchecked, "Not on `main`"; agrees.

## T-24.3 — Bounded streaming write-through pipeline

**Owner.** [#126](https://github.com/flyingrobots/keep/issues/126) and [#72](https://github.com/flyingrobots/keep/issues/72), both open. The pipeline landed through PR #193 (merged).

**On main: partly delivered.**

- Present: `transfer_layout`, `transfer_blob`, `transfer_range`, `transfer_layout_range`, `TransferBounds`, `WriteSink` and `copy_layout` in `src/pipeline/`. Laws: `read_to_write_transfers_every_verified_slice_in_order` and `cancellation_stops_before_the_next_segment_and_never_becomes_success` (`src/pipeline/tests.rs`); `read_to_write_allocates_nothing_beyond_the_sink` (`tests/transfer_pipeline_memory.rs`); `a_durable_snapshot_copies_its_exact_layout_into_a_reference_store` (`src/adapters/retention/durable_transfer_law_tests.rs`). The benchmark is `benches/transfer_pipeline.rs`.
- Not there, and the first-pass reasons stand: the page `docs/architecture/content-store/pipeline.md` says the "lower CPU" criterion "is not established", and no Worldline copy test was found under `tests/golden_file_worldline/`. A copy into a durable destination is not possible until T-24.2.

**Roadmap.** Unchecked, which agrees. Disagreement in the text: it says "Not on `main`; salvage in progress" and cites `src/adapters/pipeline/tests.rs` and `src/adapters/durable/transfer_tests.rs`; on `main` the files are `src/pipeline/tests.rs` and `src/adapters/retention/durable_transfer_law_tests.rs`.

## T-25.2 — Adapter and cutover

**Owner.** [echo#722](https://github.com/flyingrobots/echo/issues/722), open.

**On main: outside this repository.** The task is the Echo adapter and production cutover. Nothing in this repository can deliver it.

**Roadmap.** Unchecked, "outside this repository"; agrees.

## Roadmap disagreements

These entries in `ROADMAP.md` on `main` do not match what is on `main`:

1. T-14.1, T-17.1, T-17.2 and T-17.3 are checked and described as current, but ADR-0010 removed their subjects. The F-17 status still describes migration as the only entry into a version-2 store.
2. T-24.1 and T-24.3 say "Not on `main`; salvage in progress", and the F-24 status says nothing in the feature is on `main`. The port and the pipeline are on `main`.
3. T-01.2 says the typed-refusal corrections are not on `main`. They are, in part.

Smaller stale details are noted under T-18.2, T-22.4 and T-23.1. Two checked entries, T-18.1 and T-21.1, state their own gaps; whether they stay checked is a decision this page does not make.

## Execution and scope

- Evidence is source inspection of commit `b1c14ced143c33c8670ddd695976ef7a901a7698` and issue and pull request state read from GitHub on 2026-12-04. GitHub timestamps are UTC, so some read 2026-12-05.
- No tests, mutation probes, fuzz campaigns, benchmarks, crash matrices or Docker runs were executed. "Delivered" means the code and a named runtime test exist, not that the test was observed to pass.
- Each task was checked against its reopening reason and its named deliverables. This is not a criterion-by-criterion verdict; criteria that were not checked are named in the task sections.
- Searches covered `src`, `tests`, `xtask`, `conformance`, `benches` and `fuzz`. "Not found" means those searches returned nothing.
- This audit changes no roadmap checkbox and no issue. The `README.md` beside this page still lists these 19 tasks as "Not accounted" and says issue #131 "stays open"; GitHub reports [#131](https://github.com/flyingrobots/keep/issues/131) closed on 2026-12-05 (UTC). That page was not edited.

Decisions left to the maintainer: correct the roadmap entries listed above; close or re-scope #108 and #109; and name an owner for the T-18.2 ledger rows.

<!-- markdownlint-enable MD013 -->
