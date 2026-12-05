# Repository automation and documentation reconciliation audit

This page owns T-37.1 through T-37.6 and T-38.1 through T-38.3 from the originally checked roadmap at `1a586d83d5750083172d440f90e7b786d540ff0e`, lines 2111–2132 and 2139–2186. Inspected main is `b1c14ced143c33c8670ddd695976ef7a901a7698`.

The T-37 tasks have no task fields of their own; each cites issues or decision records, so the acceptance lists of those issues and the decisions of those records are the criteria. Several issues require that deleted Python laws were "ported with equivalent or stronger assertions". The Python sources are absent at the inspected commit, so that historical parity cannot be judged here and does not drive any verdict below.

ADR-0010 (`docs/adr/0010-one-storage-format.md`) deleted version 1 and migration and moved the format pages to `docs/formats/store/`. T-38.3 is judged against those pages.

## T-37.1 — xtask crate and source-structure law

**Acceptance (#44): met on main.** The crate, the 500-line law, the Rust Golden File Worldline oracle and their CI commands exist, and runtime tests assert the exact refusals. The forbidden-filename gap recorded for T-10.2 in `architecture.md` is closed at this commit.

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| A Rust `xtask` crate is the repository task boundary | `xtask/Cargo.toml`, `xtask/src/main.rs` and the `xtask` alias in `.cargo/config.toml`. `xtask/tests/cli_contract.rs` runs the binary: `missing_command_returns_the_versioned_usage_contract`, `unknown_command_is_a_silent_stdout_refusal`, `extra_argument_is_a_silent_stdout_refusal`, `repository_alias_preserves_silent_success`. | Met. |
| A deterministic law enumerates tracked and repository-unignored source modules and refuses any over 500 lines | `xtask/src/source_structure.rs` and `source_structure/source_inventory.rs` take `git ls-files --cached --others --exclude-per-directory=.gitignore` minus deleted paths. `source_module_limit_accepts_five_hundred_and_refuses_five_hundred_one`, `source_selection_ignores_only_repository_owned_patterns`, `source_scan_stops_at_the_first_violating_line`, and the replacement laws in `source_structure/tests/replacement.rs`. | Met. The 500/501 law tests the predicate; the full-checker fixtures cover executable candidates and identity replacement. |
| Forbidden filenames (feature summary; AGENTS.md list) | `source_structure/forbidden_filename.rs` lists the nine basenames. `every_prohibited_basename_refuses_in_every_parent` and `public_source_checker_refuses_an_inventoried_forbidden_basename` (a Git fixture with `src/utils.rs` through `check`). | Met. Matching is exact and case-sensitive by design (`Utils.rs` is admitted). |
| The Python checker is replaced by concept-named Rust modules, each under 300 lines | `xtask/src/golden_file_worldline/`; its largest file is `corpus_protocol.rs` at 295 lines. No `.py` file is tracked; `python_source_is_refused_by_the_pure_rust_boundary` and the extensionless and executable Python laws in `source_structure/pure_rust_tests.rs`. | Met by inspection. No test enforces the 300-line review threshold. |
| Exact corpus success and refusal; independence from the Keep crate; no corpus bytes changed | `golden_file_worldline/corpus_protocol/tests/malformed_corpus.rs`, `mutation_oracle/tests.rs` and `identity_oracle/tests.rs` assert typed refusals. No file under `xtask/src/golden_file_worldline/` imports `keep::`. | Met. `xtask` now depends on `keep` for other tasks; the oracle modules do not use it. Byte preservation of the corpus is history and was not re-derived. |
| Oracle and source law run in CI through `cargo xtask` | `.github/workflows/ci.yml` steps "Check Golden File Worldline corpus" and "Check source structure". | Met. No contract test pins those two steps. |

## T-37.2 — Documentation integrity in xtask

**Acceptance (#32, #35, #47): met on main.** One Rust boundary owns the Markdown, link and workflow checks, with exact tool versions and a corpus taken from the Git index and working tree.

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| #32: pinned Markdownlint configuration and an explicit input boundary; ignored, generated and build-output trees excluded; stable after `cargo doc` | `.markdownlint-cli2.yaml`; `xtask/src/documentation_integrity/corpus.rs` and `corpus/selection.rs`. `markdown_corpus_is_the_sorted_present_repository_set` builds a Git fixture with an ignored `target/generated.md` and a deleted tracked file and asserts the corpus is exactly `alpha.md`, `zulu.md`. | Met. The after-`cargo doc` criterion is evidenced through the ignored-`target` fixture, not by a run after documentation is built. |
| #32, #35: `git diff --check` stays separate; local commands documented | `ci.yml` step "Check repository whitespace"; `contributor_contract.rs` laws; `CONTRIBUTING.md` names the three tools and `cargo xtask documentation-integrity-check`. | Met. |
| #35: dedicated `documentation` job on pull requests and main; every action and tool pinned | `workflow_contract.rs` requires the exact trigger set, read-only permissions, the checkout and Node action commits and the reviewed step order. `documentation_job_requires_reviewed_workflow_triggers`, `drifted_checkout_action_does_not_satisfy_the_contract`, `committed_documentation_job_uses_the_rust_boundary`; `tool/tests.rs` `every_unreviewed_tool_version_is_refused`. | Met. The pinned versions are markdownlint-cli2 0.24.2, lychee 0.21.0 and actionlint 1.7.12; the roadmap summary's 0.23.2 is older than the code. |
| #35: internal links and anchors offline; external link health not gating | `tool.rs` passes `--offline --include-fragments` to lychee; `tool_arguments_preserve_the_reviewed_execution_boundary`. | Met. No scheduled external-link check was found; the criterion permits its absence. |
| #35: regression fixtures for malformed Markdown, broken anchors and invalid workflow syntax | `execution/refusal_check.rs` runs the real pinned tools against a broken fragment and an unparseable workflow and requires the exact exit code and diagnostic; CI runs it as `cargo xtask documentation-refusal-check`. | Met with a limit: no pinned-tool fixture for malformed Markdown was found. `simultaneous_markdown_failures_are_both_reported` uses a scripted runner. The criterion is conditional on tool behaviour being insufficient evidence. |
| #47: a named command owns the boundary and `verify` invokes it | `main.rs` dispatches `documentation-integrity-check` and calls the same function first inside `verify`. | Met by inspection. CI calls the individual commands, not `verify`. |
| #47: symlinks, FIFOs, ignored files, deleted files, global ignore configuration, path ordering and malformed fragments are deterministic | `corpus/tests.rs`: `symlinked_markdown_is_refused`, `fifo_workflow_is_refused`, `repository_configured_global_ignores_cannot_change_the_corpus`, `non_utf8_markdown_path_is_refused`, the two sorted-set laws; `corpus/replacement_tests.rs`. | Met. |
| #47: fail-closed tool discovery and version admission; bounded output; no Python in the job | `unreviewed_version_stops_before_tool_execution`, `documentation_job_refuses_python_execution`, `unreviewed_python_executables_are_refused`; output bounds come from `xtask/src/bounded_process/`. | Met. |

## T-37.3 — Fuzz orchestration in xtask; scheduled campaigns

**Acceptance (#33, #55): not fully evidenced.** The orchestration and the scheduled workflow exist and most refusals have exact tests. Three refusals that #55 names are implemented but no test constructs them. No current defect is alleged.

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| #33: scheduled and `workflow_dispatch` campaign from main; smoke gate kept | `.github/workflows/fuzz-scheduled.yml`; `scheduled_campaign_is_restricted_to_main`; `ci.yml` job `fuzz-smoke`. | Met. The law is a text match on the workflow source. |
| #33: `cargo-fuzz`, nightly and every action pinned; one source for bounds | `fuzz/campaign.env` holds the versions and limits; both workflows load it through `cargo xtask fuzz github-env`. `every_fuzz_workflow_action_uses_an_immutable_commit` reads every file in `.github/workflows/`. `repository_policy_preserves_every_reviewed_runtime_bound`. | Met. |
| #33: per-target runtime, input length, per-input timeout, RSS and whole-job limits | `fuzz_campaign/command/tests.rs` `run_plan_preserves_every_reviewed_resource_bound`, `build_plan_has_an_external_deadline`; `timeout-minutes: 90` on the scheduled job. | Met. |
| #33: seed bootstrap; every registered target; refuse an empty registry | `cargo xtask prepare-fuzz-corpus` precedes the run in both workflows; `empty_duplicate_and_malformed_registries_are_refused` asserts `TargetError::EmptyRegistry`; `checked_in_harness_set_is_exact_and_sorted` lists 13 targets. | Met. |
| #33: finite-lifetime failure artifacts; a non-authoritative evolving corpus; a refused restore is absence | Artifact steps use the retention days from the policy file. `only_successfully_minimized_corpora_are_retained`, `refused_corpus_restore_removes_a_root_link`, `missing_corpus_is_normal_absence`. | Met. |
| #33: documented reproduction and the regression-test rule | `fuzz/README.md` and `CONTRIBUTING.md`. | Met as documentation; it is a process rule with no executable check. |
| #55: fail-closed policy parsing | `fuzz_campaign/policy/tests.rs`: `duplicate_unknown_empty_and_missing_keys_are_exact_refusals`, `malformed_and_out_of_bound_values_are_exact_refusals`, `cross_field_bounds_refuse_unsafe_campaign_relationships`. | Met. |
| #55: target discovery compares `cargo fuzz list` with `fuzz/fuzz_targets/*.rs` and refuses disagreement | `fuzz_campaign/target.rs` returns `TargetError::Disagreement`. `cargo_registry_is_sorted_before_reconciliation` covers sorting only. | Not fully evidenced: no test that produces `Disagreement` was found. No issue owns this gap. |
| #55: every target attempted after an earlier failure; all failures reported | `every_target_runs_after_an_earlier_failure`, `swallowed_minimization_failure_is_refused`, `aggregated_process_failures_preserve_a_typed_source`. | Met with a scripted runner. |
| #55: corpus validation refuses symlinks, nonregular files, unknown directories, oversized inputs, excess files and excess aggregate bytes | `fuzz_campaign/corpus.rs` implements all six. `corpus/tests.rs` has `linked_input_is_refused`, `unknown_target_directory_is_refused`, `oversized_input_is_refused`. | Not fully evidenced: no test reaches `CorpusError::FileCountBound` or `ByteCountBound`, and the only nonregular case is a symlink. No issue owns this gap. |
| #55: workflows invoke `cargo xtask` and no Python | `fuzz_workflows_delegate_campaign_policy_and_execution_to_xtask`, `non_run_scalar_cannot_impersonate_the_fuzz_build_step`. | Met. |

## T-37.4 — Conformance oracles in xtask; bounded `b3sum`

**Acceptance (#57, #59): not fully evidenced.** The oracles and the shared bounded digest boundary are implemented and tested. The `b3sum` pin that #57 requires exists only as a CI install input, and its binary source is not admitted.

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| #57: a named command verifies both corpora; CI and guides use only `cargo xtask` | `conformance-check` in `main.rs`; `xtask/tests/cli_contract.rs` `protocol_conformance_is_one_repository_owned_silent_command`; `protocol_conformance/workflow_tests.rs` `ci_and_living_guides_route_both_corpora_through_rust`, `superseded_conformance_python_programs_are_absent`. | Met. |
| #57: bounded reads, canonical decimal and hex admission, case sets, ordering, duplicate refusal | `protocol_conformance/corpus.rs`, `canonical.rs`, `chunk_identity.rs`; `table_row_bound_precedes_later_row_semantics`, `ambiguous_decimal_and_identifier_spellings_are_refused`, `recipe_expansion_refuses_before_crossing_the_chunk_bound`, `duplicate_boundary_case_precedes_later_case_semantics`. | Met for the cases those laws name. The module has about fifteen unit laws; most coverage is the committed-corpus run in CI. |
| #57: ChunkId preimages and the CDC profile recomputed independently; scalar FastCDC parity | `protocol_conformance/cdc_profile/scalar_fastcdc.rs`, `profile.rs`, `boundary/schedule.rs`; `public_md5_recipe_freezes_first_and_last_gear_entries`, `matching_probe_byte_starts_the_next_streaming_chunk`, `schedule_observer_precedes_every_partition`. No `keep::` import under `xtask/src/protocol_conformance/`. | Met by inspection and by the CI corpus run. Parity is asserted against corpus vectors, not by a separate differential test. |
| #57: external `b3sum` admission remains pinned, bounded and fail-closed | `xtask/src/external_digest.rs` clears the environment, bounds time and output, and refuses any failure or wrong width. The version appears only as `b3sum@1.8.5` in `ci.yml`; the Rust boundary admits no version. | Not fully evidenced. [Issue #210](https://github.com/flyingrobots/keep/issues/210) records that the CI install falls back to an unadmitted third-party binary source and owns the fix. A wrong digest still refuses, so the boundary stays fail-closed. |
| #59: one shared boundary; deadline starts before the stdin write; both consumers migrated | `golden_file_worldline/b3sum_oracle.rs` and `protocol_conformance/external_digest.rs` both call `external_digest::b3sum`. `xtask/tests/process_policy_contract.rs` `external_digest_has_one_process_authority`. | Met. |
| #59: child that never reads stdin, timeout, blocked write, output bound, diagnostic encoding, non-zero exit, cleanup | `external_digest/tests.rs`: `child_that_never_reads_digest_input_obeys_the_complete_deadline` (1 MiB input, exact `ProcessError::Timeout`), `failed_digest_preserves_utf8_and_non_utf8_diagnostics`, `successful_digest_requires_silent_exact_width_output`. `bounded_process/tests.rs` `external_output_is_drained_but_refused_above_the_bound`; `bounded_process/error.rs` `cleanup_failure_retains_the_primary_source_and_reports_cleanup_context`. | Met. The timeout law uses a 50 ms deadline against a parked child, which is a deadline, not a sleep used for synchronization. |

## T-37.5 — CI hygiene

**Acceptance (#34, #40): met on main.**

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| #34: `persist-credentials: false` on every read-only checkout; `contents: read` kept | All five checkouts in `ci.yml` and the one in `fuzz-scheduled.yml` set it; both workflows declare `permissions: contents: read`. | Met by inspection. |
| #34: a lightweight policy regression check where an existing mechanism allows | `workflow_contract.rs` requires the documentation checkout's `with` block to be exactly `persist-credentials: false`; `checkout_of_an_unreviewed_revision_does_not_satisfy_the_contract`, `workflow_content_permission_cannot_grant_write_authority`. | Met for the documentation job only. No law covers the other five checkouts. [Issue #210](https://github.com/flyingrobots/keep/issues/210) extends the contract to the `quality` and `dependency-policy` jobs' action pins and tool inputs; it does not name the credential setting. |
| #34: actions pinned (feature summary) | `every_fuzz_workflow_action_uses_an_immutable_commit` checks every workflow file for 40-hex references. | Met. |
| #40: Dependabot covers `/`, `/fuzz` and `/scripts/documentation-tools` with the weekly schedule, five-PR limit and `dependencies` label | `.github/dependabot.yml`; `documentation_integrity/dependabot/tests.rs` `nonuniform_maintenance_policy_is_refused`, `prefix_confusable_maintenance_values_are_refused`. | Met. |
| #40: a deterministic regression proves every first-party manifest directory is represented | `committed_dependabot_policy_covers_every_tracked_manifest` runs the checker on the repository; `missing_manifest_scope_is_refused`, `a_standalone_manifest_still_needs_its_own_update_scope`, `workspace_members_need_no_update_scope_of_their_own`. | Met. `benchmark`, `repository-process-spawn` and `xtask` are workspace members covered by `/`. |

## T-37.6 — Child-process boundary

**Decisions (ADR-0006, ADR-0007, ADR-0008): met on main.** All three records are accepted and the code and tests follow them.

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| ADR-0006: one isolated crate sets the child working directory by descriptor; the parent is unchanged | `repository-process-spawn/src/lib.rs` holds the only `unsafe` block; `xtask/src/repository_file.rs` is its consumer. `repository-process-spawn/tests/working_directory.rs` `child_uses_the_opened_directory_without_mutating_parent_state` replaces the path, reads `original` through the retained directory and compares the parent directory; `non_directory_descriptor_refuses_before_exec`. | Met. Unix only, as the record states. |
| ADR-0006: selected sources are re-identified before and after every tool | `documentation_integrity/corpus/replacement_tests.rs` and `tests.rs` `fixed_policy_replacement_during_tool_execution_is_refused`. | Met. |
| ADR-0007: a terminal signal becomes one typed refusal and the child process group is terminated | `bounded_process/interrupt.rs` and `process_group.rs`. `terminal_interrupt_terminates_the_isolated_descendant_group` sends `SIGINT` to a real supervisor and requires the descendant's socket to disconnect; `cleanup_terminates_the_entire_child_process_group`; `a_second_terminal_signal_requires_default_termination`. | Met. Only `SIGINT` is delivered to a real process; `SIGTERM` is covered at the state level, and no test delivering `SIGHUP` or `SIGQUIT` was found. |
| ADR-0007: Git inventory and documentation tools share the deadline and cleanup | `stalled_git_process_obeys_the_inventory_deadline`; `process_policy_contract.rs` `git_inventory_uses_the_deadline_bounded_process_layer`. | Met. The contract file's laws are source-text assertions. |
| ADR-0008: failed operations retire readers within a cleanup grace, detach otherwise, and keep the primary failure | `bounded_process/reader.rs` `stalled_reader_retirement_obeys_the_cleanup_deadline` (exact `TimedOut`), `cleanup.rs` `stalled_child_reap_obeys_the_cleanup_deadline`, `inherited_descendant_pipe_obeys_the_process_deadline`. | Met. |

## T-38.1 — Fix the README gap table

**Acceptance: not met.** The criterion is that every gap-table row names an open issue or an open PR. At the inspected commit one row names a closed issue whose work is already on main.

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| Every gap-table row names an open issue or open PR | `README.md` lines 107–112. Rows #21, #82 and #86 are open. The row "Candidate-catalog preservation of every retained closure" names #125, which is closed; PR #200 delivered it and is an ancestor of the inspected commit. | Not met. The row also contradicts `src/lib.rs` and `docs/formats/store/requirements.md` (`KEEP-RETENTION-011` to `-013`), which state the gate is implemented. No issue owns this gap. |
| One issue per remaining gap (migration recovery, durable reads) | #108 and #109 were opened and are open. The README no longer lists either: durable reads are stated as delivered through PR #164, and migration is deleted. | Met at the time. The migration half is superseded by ADR-0010. #108 is still open although its subject was removed; that is tracker state, not a README defect. |
| Rewrite the "waits for a human until #19 lands" sentence | Neither that phrase nor a `#19` reference occurs in `README.md`. | Met. |
| Test plan: `cargo xtask documentation-integrity-check` | The CI documentation job runs it. It checks links and Markdown, not issue state. | The gate cannot detect a closed issue, so the acceptance has no executable evidence. |

## T-38.2 — Correct the crate doc in `src/lib.rs`

**Acceptance: met on main**, by inspection only.

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| Rewrite the stale absence sentence to the true set | The sentence is gone. `src/lib.rs` lines 9–59 state filesystem retention publication, complete-stage recovery, fenced snapshots, `DurableStore` reads and verification reports as available, and durable ingestion, garbage collection and compaction as unimplemented. | Met. |
| `cargo doc` output matches the ledger | The crate doc's retained-closure, GC-codec and absence statements agree with `KEEP-RETENTION-011` to `-013`, `KEEP-GC-001` and `KEEP-GC-002` in `docs/formats/store/requirements.md` and with the Status section of `docs/formats/store/README.md`. | Met by reading. No test pins the crate doc text: `xtask/tests/segment_store_implementation_documentation.rs` reads the README and format pages, not `src/lib.rs`. The crate doc does not name the public `pipeline` transfer exports; that is an omission, not a contradiction. |
| Test plan: `cargo test --doc` | `ci.yml` step "Test documentation". | The doctest run proves the intra-doc links and examples compile, not that the prose is true. |

Issue #130 carried the correction and is closed.

## T-38.3 — Reconcile v2 pages with each other

**Acceptance: not met.** The criterion is that no two version-2 pages disagree on a status. The two original disagreements are resolved, one by deletion, but the current pages disagree in two other places.

| Criterion | Inspected implementation and evidence | Verdict and limits |
| --- | --- | --- |
| `migration-inventory.md` against `KEEP-MIGRATION-003` | The page and the requirement no longer exist. `docs/formats/store/retired-identifiers.md` records `KEEP-MIGRATION-001` to `-008` as retired. | Superseded by ADR-0010. |
| `retention-publication.md` retained-closure paragraph has a ledger row and a test | `KEEP-RETENTION-011` in `docs/formats/store/requirements.md`. `tests/retained_catalog_publication/closure_refusal_laws.rs` has `candidate_dropping_a_retained_layout_refuses_before_any_stage` and `candidate_substituting_a_retained_chunk_refuses_before_any_stage`; `closure_model_laws.rs` has `gate_agrees_with_the_model_for_every_candidate_and_root_set`. Issue #125 is closed by PR #200. | Met on main. |
| No two pages disagree on a status: the filesystem publisher and the gate | `docs/formats/store/closure.md` line 3 says no filesystem version-2 catalog publisher uses the gate yet. `requirements.md` (`KEEP-RETENTION-011`, `-012`), `README.md` Status and `retention-publication.md` in the same directory say `FilesystemCatalogPublisher` publishes through it, and `src/adapters/filesystem_catalog_publisher.rs` calls `publish_retained_catalog_generation`. | Not met: `closure.md` is stale. No issue owns this gap. |
| No two pages disagree on a status: fencing | `docs/formats/store/retention.md` ends its implementation paragraph with "fencing and collection remain absent". The Status section of `docs/formats/store/README.md` states that `FilesystemRetentionSnapshot` holds a shared reader fence. | Not met if the sentence is read as a store status. It may be scoped to the publication authority; the page does not say so. No issue owns this gap. |
| Test plan: documentation gates plus phrase-pin contract tests | `xtask/tests/retention_store_v2_protocol_contract.rs` and its `closure_contract_laws.rs` pin protocol phrases in `closure.md` and `retention.md`. | The pinned phrases are protocol terms, not status lines, so these tests pass with both disagreements present. |

## Execution and scope

This audit is by source inspection at `b1c14ced143c33c8670ddd695976ef7a901a7698`. No tests, mutation probes, fuzz campaigns or Docker runs were executed. CI on the PR that produced this commit passed its Rust quality gates, native macOS storage, fuzz smoke and documentation integrity jobs. That shows the cited tests pass; it does not show they are sufficient.

Issue states and bodies were read with `gh` on the audit date; #125 and #130 were closed, and #21, #82, #86, #108, #109 and #210 were open. Where a row says a test was "not found", the identifier was searched for under `xtask/` and no test constructing it appeared; a differently shaped test may exist.

Many cited workflow and process-policy laws assert on source text. They show the reviewed text is present, not that a hosted runner behaves as written. The scheduled fuzz workflow's hosted behaviour was not observed.

No issue was created. Roadmap checkboxes are not changed by this audit.
