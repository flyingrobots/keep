# Testing standard enforcement profile

This profile gives the [Testing Standards](../Testing%20Standards.md) an execution and ownership model. It distinguishes current mechanisms, review obligations and missing automation. A listed requirement is not a claim that the repository already complies.

## Owners and evidence admission

The repository owner in [CODEOWNERS](../../.github/CODEOWNERS), currently `@flyingrobots`, owns this policy, suite budgets, quarantine/waiver approval and enforcement gaps until an explicit subsystem owner is recorded. A change author owns its evidence and replay artifacts. The named PR reviewer verifies them; the author cannot self-certify a risk waiver. An assigned engineer may own implementation of a gap without changing approval authority.

The [PR template](../../.github/pull_request_template.md) is the current review mechanism. Its evidence section must name each changed claim, subject, contract, oracle and falsification result. A reviewer records whether the evidence proves a product claim, a tool claim, calibration, or a static/API restriction. Tool success cannot be substituted for a storage acceptance check. Documentation-only changes identify their document outcome and validation; they do not require artificial runtime tests.

New or changed tests require review of the declarations below. Missing automation must be disclosed and resolved or covered by an explicitly approved, expiring risk decision before claiming compliance. Existing tests remain subject to audit; this profile provides no blanket grandfathering or automatic waiver.

## Required evidence record

Store substantial evidence beside the affected concept or under `docs/testing-evidence/`, and link it from the PR. A small change may put the complete record in the PR body. Each record contains:

- **Claim:** observable promise and failure consequence; product/tool/calibration/static subject; owning contract and named owner.
- **Oracle:** specified/derived/invariant/differential/change-detection class and exact independent source; any correlated-reference limitations.
- **Tests:** law names, feature gates and size classes; reason for each size and any duplicated verification.
- **Execution profile:** immutable source SHA, toolchain, debug/release profile, platform/filesystem, command, admitted dependencies and environment.
- **Ceilings:** per-test time and memory caps, allowed processes/threads/filesystem/network, enforcing runner or sandbox, and suite latency budget. Separate proposed caps from enforced caps.
- **Calibration:** named assertion, violated behavior, RED source or mutation, actual failure output and subsequent GREEN receipt; setup/compilation failures are excluded.
- **Replay:** seed or schedule recorded before launching the child, exact replay command, input classes, reducer and permanent minimized counterexample location.
- **Failure model:** fault-matrix cells including stacked faults, persisted state observed, and which process-death/power-loss assumptions were actually exercised.
- **Limitations:** unexplored inputs/schedules/platforms, missing enforcement, measurement variance, waiver approver/issue/expiry where applicable.
- **Expectation/deletion changes:** old/new contract or oracle correction; deletion criterion and location of remaining verification or unresolved risk.

Fields irrelevant to the change state why they are not applicable. Evidence retains original failures and all diagnostic attempts; a subsequent success is not a replacement artifact. Test metadata may be in a test's oracle note plus this record until a runner can admit the same declarations mechanically; review-only metadata does not implement resource enforcement.

## Present mechanisms and gaps

This table is a source inspection of [CI](../../.github/workflows/ci.yml) and the [scheduled fuzz workflow](../../.github/workflows/fuzz-scheduled.yml) at main `82374a995df095106aefe52f87ab3cb26184639d`. Repository ownership below comes from CODEOWNERS, not an invented implementation assignment. “Gap” means unresolved compliance work, not approved risk acceptance.

| Obligation | Present mechanism | Missing enforcement / next observable outcome | Accountable owner |
| --- | --- | --- | --- |
| Change kind, subject, oracle and calibration | Required PR evidence section and named reviewer; manual admission. | CI does not admit complete per-claim evidence or validate RED source coordinates. A future validator must reject missing/invalid records with a specific reason. | `@flyingrobots`; author supplies evidence. |
| Rust profiles and policy | CI executes debug/release workspace tests, doctests, feature checks, formatting, Clippy and dependency checks. | Green execution is not evidence that assertions are independent or calibrated. Review still checks those claims. | `@flyingrobots`. |
| Test size, resource ceilings and suite latency | Documentation and fuzz jobs have job deadlines; the fuzz runner admits bounded campaign policy. The [documentation-policy resource profile](#documentation-policy-resource-profile) enforces a per-test deadline, owned scratch state, a cleared environment and a Linux address-space ceiling on its declared tests. The [large-input release lane](#large-input-release-lane) has a job deadline and a step deadline, and records its wall time and peak resident set on every run. | Every other Rust test has no per-test size admission or time/memory ceiling. No test has a filesystem/network sandbox, and small-class denial is unenforced; flyingrobots/keep#238 owns that decision. Measure suite distributions before setting further numeric budgets. | `@flyingrobots`. |
| External seed retention and minimized reproducers | Fuzz inputs/seeds and failure-artifact upload exist; the scheduled workflow manages corpus artifacts. | This does not establish outside-process seed/schedule capture or mandatory reduction for every property, concurrency and crash test. A launch wrapper must persist a replay record before child execution and retain it on failure. The generated read histories in `tests/differential_read_histories.rs` run three constant seeds only: no lane accumulates new seeds for them yet; [#420](https://github.com/flyingrobots/keep/issues/420) owns that lane. | `@flyingrobots`. |
| Live parser fuzzing, sanitizer/assertion configuration and corpus regression replay | CI builds and runs the targets registered in `fuzz/Cargo.toml` through `cargo xtask fuzz build/run --profile smoke`, with campaign bounds admitted by the fuzz policy. It prepares deterministic seeds; the scheduled workflow validates, minimizes and retains evolving corpora. | Registered-target execution does not prove that every trust-boundary parser, decoder, codec and format reader has a live target. Record a boundary-to-target inventory and gaps. Record each target's actual sanitizer and assertion configuration with execution evidence; the workflow alone does not establish these controls. Give permanent minimized counterexamples a named CI replay command and receipt; seed preparation or a non-authoritative evolving cache alone does not prove every historical regression is replayed. | `@flyingrobots`; parser owners once named. |
| Quarantine and XFAIL symmetry | Policy and PR review only. | No dedicated runner/ledger currently establishes expiry, continued diagnostic execution, first-failure preservation or unexpected-pass rejection. Implement and validate these outcomes before describing a test as quarantined or XFAIL-compliant; `#[ignore]` is insufficient. | `@flyingrobots`. |
| Fault coverage and persistence model | Debug and optimized production process-death campaigns run in CI. | Enumeration does not establish each promised fault type, stacked failure or power-loss persistence model. Own a subsystem fault matrix and attach actual reopened-state evidence for each claimed cell. | `@flyingrobots`; affected subsystem owner once named. |
| Trust and latency review | Owners review PR evidence. | No suite-wide measured SLO, flake budget or quarterly trust report is established by these workflows. Record baseline distributions, choose budgets and publish the first review before claiming this mechanism exists. | `@flyingrobots`. |

Gap implementation must be split at independently working boundaries: evidence admission, resource-limited execution, replay preservation, quarantine/XFAIL operation and measured suite reporting have different observable outcomes. Do not build source-string tests that freeze a future runner's internal shape. Verify each tool through its own contract, and retain product tests separately.

## Runtime and budget admission

An execution profile names its test set, owner, machine/container class, admitted resources, per-test deadline and memory ceiling, suite p95 budget, flake budget, artifact destination and enforcing mechanism. Numeric budgets require recorded measurements on that profile and a rationale for headroom. The owner approves the profile; a change to a budget includes before/after measurements and cannot conceal a regression by relabeling size.

Small profiles must deny filesystem/network and spawned-process/thread use, not merely recommend avoiding them. Medium profiles own scratch directories, isolate parallel workers, deny egress and admit only named local dependencies. Large profiles retain schedule/fault reproducibility and run in their recorded stage. A container alone does not establish any of these properties; state its actual resource and namespace restrictions.

Failure artifacts identify the profile and exact command, build SHA, seed/schedule, enforcing limit, expected and observed behavior, logs and replay input. Performance experiments additionally record hardware, baseline, run ordering, confounders and distributions. Deadlines prevent resource exhaustion; their elapsed time is not a storage correctness oracle.

## Documentation-policy resource profile

This section is the execution-profile record for the documentation-policy tests. It replaces the waiver granted in PR #106, which expired on 2026-10-17. The [launcher rationale](../../xtask/src/resource_profile/rationale.md) explains the mechanism.

| Field | Value |
| --- | --- |
| Command | `cargo xtask documentation-policy-profile` |
| CI stage | The `Run documentation-policy tests under their resource profile` step of the `Rust quality gates` job in [CI](../../.github/workflows/ci.yml), on `ubuntu-latest`. |
| Source | `xtask/src/resource_profile/`; the declared set is `declared_documentation_tests.rs` in that directory. |
| Test set | Every test under `documentation_integrity` in the `xtask` unit-test executable, each declared small or medium. The declaration file is the only list; the runner refuses when the executable and the declaration disagree, and its last output line reports how many tests it admitted. |
| Profile | Debug test executable, built with the locked dependency graph. Each test is one child process. |
| Owner | `@flyingrobots`. |
| Artifact destination | The job log. Each admitted test is one line with its class and elapsed time; a refusal prints the typed diagnostic and the test's own output. |

Ordinary `cargo test` still runs the same tests without the profile. The profile is an additional gate, not a replacement.

### Enforced controls

| Control | Small | Medium | Enforcing mechanism |
| --- | --- | --- | --- |
| Deadline per test | 10 s | 60 s | `bounded_process::capture` kills the child's process group and reaps it. |
| Address-space ceiling per process, Linux only | 1 GiB | 4 GiB | A stage process sets soft and hard `RLIMIT_AS` with `rustix::process::setrlimit`, then becomes the test executable. Descendants inherit the limit. |
| Scratch state, `TMPDIR` only | One empty directory per test | One empty directory per test | The launcher creates it, passes it as `TMPDIR` and removes it. |
| Environment | `LC_ALL`, `PATH`, `TMPDIR`, `KEEP_RESOURCE_PROFILE` | The same | The launcher clears the environment and sets only these. |
| Captured output per stream | 1 MiB | 1 MiB | `bounded_process` refuses a larger stream, and the launcher reports it with the test name. |

On a platform other than Linux the command refuses with `a N-byte address-space ceiling is not enforceable on this platform` and runs nothing. macOS returns `EINVAL` when the address-space, data or resident-set limit is lowered; with the refusal removed, the stage reports `Invalid argument (os error 22)` on macOS 27.

The ceiling bounds each process, not the process tree. A test that starts N children can use N times the figure, because every child inherits its own copy of the limit.

The scratch directory replaces `TMPDIR` only. The test's working directory stays inside the checkout, so a write through a relative path is not contained.

### Adding or renaming a documentation-policy test

When you add, rename or remove a test under `xtask/src/documentation_integrity/`, make the same change in `xtask/src/resource_profile/declared_documentation_tests.rs`. Put the test's name, without the `documentation_integrity::` prefix, in `SMALL` when the test only computes in memory, and in `MEDIUM` when it touches the filesystem, a child process or the repository. Until you do, the profile step in CI refuses and lists each undeclared or absent name.

### How the limits were chosen

The deadlines come from a measurement. The ceilings do not.

- **Deadlines.** On 2026-12-04, at commit `9612e274`, each of the 91 tests then declared ran once through the launcher on macOS 27 (Apple silicon, debug build), timed from outside the launcher. The slowest small test took 36 ms and the slowest medium test took 489 ms; all 91 took 2.8 s together. The deadlines leave more than 100 times that headroom, because a deadline exists to stop a hang and not to assert speed. On hosted `ubuntu-latest`, at commit `b7ba0a5a`, the [profile step](https://github.com/flyingrobots/keep/actions/runs/47497993173/job/145605449356) reported 2 ms for the slowest small test and 151 ms for the slowest medium test, and the whole step took 5 s. Those times are measured inside the runner, so they exclude its own start-up; the macOS times include it.
- **Ceilings.** The peak address space of these tests has not been measured. The ceilings are round numbers: 1 GiB for a test that computes in memory, and 4 GiB for a test that also runs Git. The evidence for them is two-sided and comes from hosted Linux runs. In [run 47497993173](https://github.com/flyingrobots/keep/actions/runs/47497993173/job/145605449356) every declared test is admitted under its ceiling and a probe that reserves exactly its ceiling is refused. In [run 47495695110](https://github.com/flyingrobots/keep/actions/runs/47495695110/job/145598248709), at commit `9612e274` with the ceiling not yet applied, the same probe is admitted and its law fails.

I accept the two ceilings as a deviation from the rule in [Runtime and budget admission](#runtime-and-budget-admission), which requires recorded measurements and a headroom rationale for a numeric budget. The 1 GiB and 4 GiB ceilings land unmeasured. The evidence I accept in place of a measurement is that hosted Linux admits every declared test under its ceiling and refuses a probe that reserves its whole ceiling. This deviation expires on 2027-01-15. flyingrobots/keep#243 owns the measurement.

Change a limit only with a new measurement on the profile it applies to.

### Evidence

The runtime laws are in `xtask/tests/resource_profile_contract.rs`, with the ceiling and stage laws in `resource_profile_contract/ceiling_laws.rs` beside it. The declared-set and artifact-report laws are in `declared_set_tests.rs` and `test_executable_tests.rs` under `xtask/src/resource_profile/`. They are tool evidence. They establish nothing about Keep storage.

| Law | Shows | Where it runs |
| --- | --- | --- |
| `a_test_past_its_deadline_is_stopped_and_names_the_limit` | A test that never finishes is stopped and reported with its deadline. | Linux CI and macOS. |
| `a_test_reserving_its_whole_ceiling_is_rejected_and_names_the_limit` | A test that reserves exactly its ceiling is refused and reported with the ceiling. | Linux CI only. |
| `an_admitted_test_runs_under_a_declared_ceiling` | A test within its ceiling still runs. | Linux CI only. |
| `a_declared_ceiling_is_refused_where_it_cannot_be_enforced` | A declared ceiling is refused on a platform that cannot apply it. | Non-Linux only. No hosted job runs it. |
| `the_stage_refuses_a_ceiling_it_cannot_apply` | The stage refuses by itself, not only through the launcher. | Non-Linux only. No hosted job runs it. |
| `a_descendant_cannot_raise_the_ceiling_it_inherited` | A process under the ceiling cannot raise the hard limit. | Linux CI only. |
| `a_descendant_may_keep_the_ceiling_it_inherited` | The positive control: a second stage that keeps the ceiling runs its test. | Linux CI only. |
| `a_test_flooding_its_output_is_refused_and_names_the_bound` | A test that writes more than 1 MiB to standard output is refused and reported with the bound. | Linux CI and macOS. |
| `a_failing_test_stays_visible_through_the_profile` | A failing test's own assertion message reaches the diagnostic. | Linux CI and macOS. |
| `a_name_that_selects_no_test_is_refused_instead_of_admitted` | A launch that runs no test is not counted as a pass. | Linux CI and macOS. |
| `a_profiled_test_sees_a_cleared_environment_and_scratch_the_launcher_removes` | An ambient variable does not reach the test, and its scratch state is removed. | Linux CI and macOS. |
| `an_empty_declared_set_is_refused` | A profile with no tests refuses. | Linux CI and macOS. |
| `a_scoped_test_missing_from_the_declaration_is_refused`, `a_declared_test_the_executable_lacks_is_refused` | The profile refuses when the declared set and the executable disagree. | Linux CI and macOS. |

### Remaining gaps

These controls are not enforced. Do not describe the profile as providing them.

- **Network restriction.** A profiled test can open sockets. flyingrobots/keep#238 owns the mechanism decision.
- **Small-class denial.** A small test can still use the filesystem, start processes and start threads. The class is a reviewed declaration only. flyingrobots/keep#238 owns the decision.
- **macOS memory ceiling.** None exists; the command refuses there.
- **Escaping descendants.** A descendant that leaves the process group, or that closes its inherited output streams and outlives a passing test, is not terminated.
- **Measured memory peak.** The ceilings are not derived from a measured distribution. This is the accepted deviation above; flyingrobots/keep#243 owns it and it expires on 2027-01-15.
- **Per-tree memory.** The ceiling is per process. Nothing bounds the sum over a test's children.
- **Working directory.** Only `TMPDIR` is owned scratch. Writes through relative paths land in the checkout.
- **Cleanup failure after a deadline.** If killing or reaping the child fails after a timeout, the diagnostic names the test and the process error, not the deadline variant.
- **Release profile.** Only the debug test executable is profiled.
- **Suite latency and flake budgets.** No p95 or flake budget is set for this profile.
- **Classification of a ceiling hit.** A test that survives a refused allocation and then fails is reported as a failed test, without naming the ceiling.

## CI job layout and budgets

This section is the execution-profile record for the required jobs of [CI](../../.github/workflows/ci.yml) since flyingrobots/keep#460. Before it, `Rust quality gates` and `Native macOS storage` each ran their debug and release suites in series, and nothing was cached.

| Field | Value |
| --- | --- |
| Budget | The slowest required job finishes in at most 10 minutes of wall time on a warm cache. The cold-cache time is recorded, not budgeted. |
| Owner | `@flyingrobots`. |
| Enforcing mechanism | Review of the measured times below. The macOS jobs carry `timeout-minutes: 30` as a resource deadline, not as the budget; the Linux jobs cannot carry a job key other than `name`, `runs-on` and `steps` under the [tool-install contract](../dependencies/ci-installed-tools.md), so they keep GitHub's default deadline. No mechanism fails a run that exceeds 10 minutes. |
| Coverage guard | [The test-command inventory](../../xtask/src/documentation_integrity/workflow_contract/test_command_inventory.rs), run by `cargo xtask documentation-integrity-check`, refuses a workflow in which any `cargo` command of the pre-split workflow (main `7495d7a0747b51a2d1ae1dc3b3ec2fb7011007f3`) does not run exactly once, in the same profile, on the same runner and APFS variant, in an unconditional step of an unconditional job. A law proves its table is exactly that workflow's commands. A second table holds the reviewed commands added since. |
| Build cache | [`actions/cache` 6.1.0](../dependencies/actions-cache-6.1.0.md), keyed on the job, profile, runner and the hash of `Cargo.lock` and `rust-toolchain.toml`, with no fallback key. |
| Artifact destination | The job logs and the step timings of each run. |

### Job layout

| Job | Runner | Commands |
| --- | --- | --- |
| `Rust quality gates` (`quality`) | `ubuntu-latest` | Golden File Worldline and conformance corpora, the debug crash matrix, source structure, formatting, feature checks, Clippy, doctests, the documentation-policy profile, documentation build, MSRV and fuzz-target checks. |
| `Rust debug tests` (`debug-tests`) | `ubuntu-latest` | `cargo test --workspace --all-features --locked`. |
| `Rust release tests` (`release-tests`) | `ubuntu-latest` | The optimized crash matrix and the release suite with every feature but `keep/large-input-lane`. |
| `Native macOS storage` (`macos`) | `macos-15` | On default APFS: the debug crash matrix and the debug suite. |
| `Native macOS storage (release)` (`macos-release`) | `macos-15` | Clippy; on default APFS: the optimized crash matrix and the release suite. |
| `Native macOS storage (case-sensitive APFS)` (`macos-case-sensitive`) | `macos-15` | On a case-sensitive image: the debug suite. |
| `Native macOS storage (case-sensitive APFS recovery)` (`macos-case-sensitive-recovery`) | `macos-15` | On its own case-sensitive image: the volume-reattachment law and the debug crash matrix. |
| `Documentation and workflow integrity`, `Runtime fuzz smoke`, `Dependency policy` | `ubuntu-latest` | Unchanged. |
| `Large-input release lane` (`large-input-lane`) | `ubuntu-latest` | Added by flyingrobots/keep#450; unchanged here and not covered by the build cache. |
| `Provisioned filesystem campaigns` (`filesystem-campaigns`) | `ubuntu-latest` | Added by flyingrobots/keep#480: the debug crash matrix and the `catalog_writer` laws on a [provisioned ext4 filesystem](#provisioned-filesystem-campaigns), and default Btrfs provisioned and observed. |
| `Keep CI` (`keep-ci`) | `ubuntu-latest` | Added by flyingrobots/keep#465: the [aggregate gate](#aggregate-ci-gate) over every job above. No `cargo` command. |

The case-sensitive jobs no longer inherit the default-APFS scratch selection that the serial job set before mounting the image. Every case-sensitive command already names its scratch location inline (`KEEP_TEST_SCRATCH_ROOT` or `TMPDIR`), the suite also sets `KEEP_TEST_EXPECT_APFS_VARIANT` inline, and the reattachment law and the crash matrix do not read that variable, so each command observes the same filesystem as before. The reattachment law and the crash matrix now run on a fresh image instead of one the suite has used; each creates its own store, and neither reads state the suite leaves behind.

### Debug-profile cost of `blake3`

The workspace compiles `blake3` at `opt-level = 3` in the development profile; see the [`blake3` admission](../dependencies/blake3-1.8.9.md#optimized-in-the-development-profile). Measured locally on an Apple M-series host, debug profile, each target run alone through `cargo test --test <target>`:

| Target | Before | After |
| --- | --- | --- |
| `catalog_verification_ceiling` | 122.2 s | 28.6 s |
| `single_format` | 49.5 s | 9.0 s |
| `golden_file_worldline` | 25.9 s | 4.1 s |
| `differential_read_histories` | 24.6 s | 2.1 s |
| `catalog_model` | 11.7 s | 2.8 s |

No test, threshold, input size or profile changed. The timings above were measured before the large-input lane of flyingrobots/keep#450 merged; this change moved no law into that lane, and the lane runs as its own job (see [Large-input release lane](#large-input-release-lane)).

### Job timings

Wall time is from a job's first step to its last, which excludes runner queueing. All runs were on 2026-12-16.

| Job | Before: main, run 49841825205 | After, cold cache: run 49858736027 | After, warm cache: run 49865623717 |
| --- | --- | --- | --- |
| `Rust quality gates` | 13 min 06 s (debug and release suites included) | failed early on an undeclared policy test | 1 min 52 s |
| `Rust debug tests` | in `Rust quality gates` (step 457 s) | 4 min 00 s | 2 min 43 s |
| `Rust release tests` | in `Rust quality gates` (steps 149 s and 33 s) | 3 min 08 s | 2 min 38 s |
| `Native macOS storage` | 22 min 05 s (all macOS work) | 5 min 14 s | 3 min 29 s |
| `Native macOS storage (release)` | in `Native macOS storage` | 5 min 10 s | 4 min 09 s |
| `Native macOS storage (case-sensitive APFS)` | in `Native macOS storage` (step 535 s) | about 10 min, recovery steps included | 11 min 25 s, recovery steps included |
| `Runtime fuzz smoke` | 5 min 35 s | 5 min 39 s | 6 min 13 s |
| `Documentation and workflow integrity` | 41 s | 35 s | 36 s |
| `Dependency policy` | 28 s | 24 s | 27 s |

The case-sensitive job was the slowest after the split. Its debug suite took 461 s and 569 s in the two runs, of which the `keep` unit tests took about 270 s: they are bound by `F_FULLFSYNC` on the sparse image, not by computation, and the same tests take about 92 s on the runner's default volume. The reattachment law and the crash matrix therefore moved to their own job; the table below measures that final layout at d4b62233. Attempt 1 restored the caches saved by the earlier runs (the recovery job's key was new, so it ran cold); before attempt 2 every cache entry of the pull request was deleted, so attempt 2 is fully cold.

| Job | Warm: run 49869771291 attempt 1 | Cold: run 49869771291 attempt 2 |
| --- | --- | --- |
| `Rust quality gates` | 1 min 56 s | 2 min 42 s |
| `Rust debug tests` | 3 min 19 s | 3 min 08 s |
| `Rust release tests` | 2 min 32 s | 3 min 09 s |
| `Native macOS storage` | 5 min 25 s | 5 min 29 s |
| `Native macOS storage (release)` | 3 min 21 s | 5 min 19 s |
| `Native macOS storage (case-sensitive APFS)` | 8 min 19 s | 9 min 16 s |
| `Native macOS storage (case-sensitive APFS recovery)` | 1 min 49 s (cold) | 1 min 50 s |
| `Runtime fuzz smoke` | 5 min 40 s | 6 min 05 s |
| `Documentation and workflow integrity` | 34 s | 40 s |
| `Dependency policy` | 28 s | 24 s |

The slowest required job is `Native macOS storage (case-sensitive APFS)`: 8 min 19 s warm and 9 min 16 s cold, against 22 min 05 s for the serial macOS job before. Its margin is thin because the suite's I/O cost on the sparse image varies between runs (461 s to 569 s observed); a faster case-sensitive medium or more test threads would change the command or the medium and is left to a separate decision. The cache saves little on macOS because the suites there are bound by synchronous I/O, not by compilation.

### Layout gaps

- **No failing budget.** A run over 10 minutes is visible only in review.
- **Unread setup steps.** The inventory reads `cargo` commands and the scratch-selection and mount steps. It does not read the toolchain, cache or tool-install steps, or a step that writes `$GITHUB_ENV` with another value between a selection and a command.
- **Shared quota.** One lockfile hash stores about 4.1 GB of entries across the seven keys then in use (the Linux debug-suite entry alone is 1.3 GB), against the repository's cache quota. Eviction makes a job cold again; cold times are recorded above.

## Aggregate CI gate

`Keep CI` (`keep-ci`), the last job of [CI](../../.github/workflows/ci.yml), is the one check that the `main` ruleset is meant to require (flyingrobots/keep#465). It needs every other job of the workflow directly, runs with `if: ${{ always() }}` so it still runs when a job it needs failed, was cancelled or was skipped, and its single step fails unless `toJSON(needs)` is a non-empty set in which every `result` is `success`. GitHub counts a skipped check as passing, including a job skipped because a job it needs failed, so requiring the individual jobs would not fail closed; requiring one gate also lets jobs be added, split or renamed without a ruleset change.

| Field | Value |
| --- | --- |
| Owner | `@flyingrobots`. |
| Enforcing mechanism | [The aggregate-gate contract](../../xtask/src/documentation_integrity/workflow_contract/aggregate_gate.rs), run by `cargo xtask documentation-integrity-check`, reads the parsed workflow and refuses it when any other job is missing from the gate's `needs`, the gate names an undefined or repeated job, the gate's condition is not `${{ always() }}`, the gate or a job it needs carries `continue-on-error`, or the gate's step is anything but the reviewed all-success check over the whole `needs` context. |
| Calibration | Deliberate upstream outcomes on the pull request of flyingrobots/keep#465: a failing job, a skipped job and a cancelled run each made `Keep CI` fail. The runs are recorded in that pull request. |
| Required status | Not yet required. Until the owner adds `Keep CI` to the `proteckt` ruleset as a required status check, the gate runs and reports but nothing requires it. |
| Budget | `timeout-minutes: 5`; the step reads one JSON value. |

### Gate gaps

- **Ruleset.** The requirement itself is a repository setting outside the workflow; this record changes when the owner applies it.
- **Other workflows.** The gate covers `ci.yml` only. The scheduled fuzz workflow is not a merge check.

## Large-input release lane

This section is the execution-profile record for the large-input lane, the allocation laws at sizes too large for the default suite. [pipeline.md](../architecture/content-store/pipeline.md#the-large-input-lane) lists its laws and sizes and says how a law joins it.

| Field | Value |
| --- | --- |
| Command | `cargo test --release --locked --features large-input-lane --test large_input_lane -- --test-threads=1`, which CI wraps in `/usr/bin/time --verbose`. Every figure below is measured with this serial form; `xtask/tests/large_input_lane_contract.rs` holds this row, pipeline.md and the CI step to the same command. |
| Switch | The `large-input-lane` cargo feature, the only selector. The target is `required-features`, so without it an unfiltered run leaves the target out silently and naming it with `--test` is an error naming the feature. In a debug build each lane law is ignored with the command as its reason. |
| CI stage | The `Large-input release lane` job (`large-input-lane`) in [CI](../../.github/workflows/ci.yml), on `ubuntu-latest`, on every pull request and every push to `main`. A `Build the large-input lane` step compiles it first, so the lane step's deadline does not include compilation. |
| Test set | Every test in `tests/large_input_lane.rs`; each is one `lane_law!` line. |
| Profile | Release test executable, locked dependency graph, one test thread, one process. Memory only: the laws use no filesystem, network, spawned process or sleep. |
| Owner | `@flyingrobots`. The issue that adds a law owns that law's share of the budget. |
| Artifact destination | The job log: one line per law, then GNU `time` output with the wall time, CPU time and maximum resident set of the run. |

One test thread is deliberate. With the default parallel harness, four laws each hold a 256 MiB source, destination and input at once: locally that raised peak resident memory from 1.35–1.49 GB to 2.38–3.47 GB, varying with scheduling, while wall time fell from about 35 s to about 9 s. A serial run keeps peak memory to one law's working set and makes it comparable from run to run.

### Budget and enforcement

| Limit | Value | Enforcing mechanism |
| --- | --- | --- |
| Lane step wall time | 5 minutes | `timeout-minutes: 5` on the `Run the large-input lane` step: GitHub Actions cancels the step and fails the job. |
| Job wall time, including checkout, toolchain and release build | 20 minutes | `timeout-minutes: 20` on the job. |
| Peak resident set of the run | 2 GiB | Review only. GNU `time` reports it on every run; nothing fails the job when it is exceeded. |

`xtask/tests/large_input_lane_contract.rs` holds the job's name, runner, both deadlines, the build-then-run order, the absence of `if` and `continue-on-error`, and the manifest's feature gate. Those laws are static evidence about the workflow; they do not show that a lane law passed.

### Measurements

Locally, at `42856989` on 2026-12-16, on an Apple M1 Pro (macOS 26.7.3, `rustc 1.96.0`, release, one test thread), three consecutive runs of the lane command took 38.80, 35.07 and 34.95 s wall time, with a maximum resident set of 1,407,549,440, 1,489,387,520 and 1,347,944,448 bytes (`/usr/bin/time -l`).

The first three hosted runs on `ubuntu-latest`, from the job logs (GNU `time` for the lane step; step and job timestamps from the Actions API):

| Run | Commit | Lane step wall time | CPU time (user + system) | Maximum resident set | Release build step | Whole job |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| [49842524842](https://github.com/flyingrobots/keep/actions/runs/49842524842/job/153579703999) | `42856989` | 24.77 s | 22.97 + 1.77 s | 790,612 KiB | 16 s | 52 s |
| [49849904453](https://github.com/flyingrobots/keep/actions/runs/49849904453/job/153606016559) | `da145fe3` | 21.71 s | 20.15 + 1.51 s | 790,560 KiB | 12 s | 47 s |
| [49849904453, attempt 2](https://github.com/flyingrobots/keep/actions/runs/49849904453/job/153622457510) | `da145fe3` | 22.11 s | 20.50 + 1.57 s | 790,692 KiB | 15 s | 50 s |

Across the three runs the lane step took 21.71 to 24.77 s and peaked at 790,560 to 790,692 KiB (about 772 MiB); the whole job took 47 to 52 s. The peak barely moves because one thread runs the laws in a fixed order on fixed inputs.

Only this job runs the lane. The release test steps of the `Rust release tests` and `Native macOS storage (release)` jobs name every other feature explicitly instead of `--all-features`, and `xtask/tests/release_feature_list_contract.rs` derives the expected lists from the member manifests, so a new feature that those steps do not test, or the lane feature added back, fails it. macOS is excluded deliberately: the lane's laws use memory only, not the filesystem, so APFS adds no evidence, and its default parallel harness would hold up to about 3.5 GB on a smaller runner while duplicating the Linux job.

**Headroom.** The lane step deadline is more than ten times the slowest hosted run, and the job deadline is more than twenty times the slowest whole job, so either one stops a hang, not a slow runner. The 2 GiB memory limit is about two and a half times the hosted peak and leaves the 16 GB hosted runner with ample room. When a law joins the lane, its pull request records the lane's new wall time and peak in this table; a figure past a limit changes the limit here, with the measurement, in the same pull request.

### Lane gaps

- **Required status.** GitHub records no required checks for this repository. The active ruleset, `proteckt`, enforces non-fast-forward pushes, branch deletion protection and signed commits. The lane is one of the jobs the [aggregate gate](#aggregate-ci-gate) `Keep CI` needs, so it becomes required when the owner makes `Keep CI` a required status check.
- **Memory ceiling.** The 2 GiB limit is reviewed, not enforced; no address-space or cgroup limit applies to the lane step.
- **Per-test deadline.** The deadline covers the whole lane step, not each law.
- **Platforms.** Only hosted Linux x86_64 runs the lane; macOS and other architectures do not. A local `cargo test --all-features --release` still runs it.
- **Path filtering.** The lane runs on every pull request, not only those touching `src/`, `tests/` or `Cargo.lock`: the workflow contract admits only unfiltered triggers.
- **Protocol-maximum chunk counts** through the detector need at least 16 GiB of input and are not exercised.

## Provisioned filesystem campaigns

This section is the execution-profile record for `cargo xtask filesystem-campaign` (flyingrobots/keep#480), which runs a test command on an empty filesystem of a named kind and removes that filesystem afterwards. It is tool evidence: it shows where a test ran, not that Keep supports the filesystem. What Keep admits is in [filesystem platforms](../architecture/filesystem-platforms.md).

```sh
cargo xtask filesystem-campaign <ext2|ext2-as-ext4|ext2-with-extents|ext3|ext3-as-ext4|ext4|ext4-with-inline-data|btrfs> [--required] [--uses KEEP_TEST_SCRATCH_ROOT|TMPDIR] [-- COMMAND [ARGUMENT]...]
```

Without a command it provisions, reports and removes. Name the root the tests have to use with `--uses`. Build the tests before a campaign, because the image has 1 GiB and the compiler writes to `TMPDIR` too:

```sh
cargo test --locked --all-features --test catalog_writer --test linux_filesystem_admission --no-run
cargo xtask filesystem-campaign ext4 --uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features --test catalog_writer
cargo xtask filesystem-campaign ext4 --uses TMPDIR -- cargo xtask durability-crash-matrix
```

| Field | Value |
| --- | --- |
| Source | [`xtask/src/filesystem_campaign.rs`](../../xtask/src/filesystem_campaign.rs) and the directory beside it. |
| Needs | Linux, loop devices, `mkfs` for the kind, a kernel driver for it, and `sudo` without a password. Run it as an ordinary user: root is refused, because the tests must run as an ordinary store owner. |
| Privileges | `sudo -n` runs `true` as a check, `mount`, `umount`, and `install -d` for the two scratch directories. The image is made and the campaign runs as the caller. A tool under `sudo` runs to its own end: the caller may not kill it, and one that outlived the release could make the removed workspace again. There is no deadline for it, and the first signal takes effect when it has ended. After success, a process it leaves behind with its error output open is waited for one more second. After any other end of `sudo` the wait lasts until the error output is closed, because `sudo` or its monitor process may have been killed while the tool still runs. The cost: when a tool fails and leaves a process that never closes the error output, the command waits until a second signal. If `sudo` or its monitor is killed and the tool had already closed its error output, the tool is not seen and can outlive the release. The check with `true` comes before there is anything to release, and gives up after one minute, plus at most two seconds to clean up. |
| Kinds | `ext2`, `ext3`, `ext4` and `btrfs` are made with their own `mkfs` and mounted with the driver of the same name. `ext2-as-ext4` and `ext3-as-ext4` are mounted by the `ext4` driver. `ext2-with-extents` is ext2 made with the `extents` feature, which only the `ext4` driver mounts. `ext4-with-inline-data` is ext4 made with the `inline_data` feature. The [ext admission record](../testing-evidence/ext-filesystem-admission.md) uses them. |
| Placement before | `KEEP_TEST_SCRATCH_ROOT` and `TMPDIR` are opened, and the mount under each descriptor is read from `/proc/self/mountinfo`. Each must have the requested type, be mounted at the campaign's mount point, sit on a loop device whose backing file is the campaign's image, and, for Btrfs, carry neither `nodatacow` nor `nodatasum`. No other mount may be at or below the mount point. Otherwise the campaign does not start. A temporary directory whose path is not exact UTF-8 text is refused, because the mount table is compared as text. |
| Placement after | The descriptors stay open during the campaign. Afterwards each path must still lead to the same directory on the same mount, and still no other mount may be at or below the mount point. The report gives the mount identifier, device and inode. |
| Use | Read from the open descriptors: whether an entry was made or removed directly in the admitted directory. The root named by `--uses` must have been used. Without `--uses`, one of the two must have been. |
| Processes | When the campaign's process has ended, what is left of its process group is killed, before the check and the unmount. |
| Reserved space | The image's blocks are allocated before formatting, `mkfs` is told not to discard them, and they are allocated again after formatting, because `mkfs` still gives some back on a host filesystem such as tmpfs. An image that has fewer blocks than that is refused. A mounted filesystem can still discard blocks, as Btrfs does with blocks it frees, so a host disk that fills up during a campaign can fail its writes. |
| Unavailable kind | Reported as `SKIPPED` with the reason, exit 0. With `--required`, a failure. A missing driver counts only when `mount` itself reports an unknown filesystem type. A tool that is present and fails, or a full disk, is always a failure. |
| Cleanup | The mount and then the mount point, the image and their directory are removed after success, failure, or the first terminal signal. A busy unmount is asked again for 10 seconds. Only the mount of the campaign's own image is unmounted, and removal is not recursive, so a foreign mount or an unexpected file stops it. The error then names what is left. |
| Older workspaces | Other `keep-fs-*` directories beside the campaign's own are named in the report and never touched. |
| CI stage | The `Provisioned filesystem campaigns` job (`filesystem-campaigns`), on `ubuntu-latest`: the laws that need real mounts, the debug crash matrix and the `catalog_writer` laws on ext4, admission of ext4 and refusal of the five ext2 and ext3 kinds on every route, refusal of a store in ext4 directories without the extents flag and its admission as a copy or with the flag set, a namespace directory without the flag, refusal to initialize on ext4 with `inline_data`, and default Btrfs provisioned and observed. [The test-command inventory](../../xtask/src/documentation_integrity/workflow_contract/test_command_inventory.rs) refuses a workflow that drops one of them, its `--required` or its `--uses`. |
| Laws with real mounts | [`real_mount_tests.rs`](../../xtask/src/filesystem_campaign/real_mount_tests.rs). They are ignored in an ordinary test run. The job selects them, and each asks for its filesystem with `--required`, so there they run or fail. |
| Owner | `@flyingrobots`. |
| Artifact destination | The job log: the kind that was made, the mount and directory admitted for each root, which roots were used, whether the mount table changed, and the release. |

The report states the kind that was made and, separately, what is observed, because the observation alone does not tell the ext kinds apart. The type in `mountinfo` names the driver: an ext2 or ext3 image mounted with `-t ext4` reports `ext4`. This command names both: the kind it made, and the type it observed.

### Recover a workspace that was left behind

`SIGKILL`, a second terminal signal or a panic ends the command without its cleanup. The campaign's own processes, or a tool under `sudo`, can then still be running.

1. Stop the processes of the campaign first. They keep the mount busy, and `sudo fuser --verbose --mount DIRECTORY/m` lists them.
2. List the mounts at and below it: `grep DIRECTORY/m /proc/self/mountinfo`. Unmount the deepest path first, with `sudo umount PATH`. Mounts can be stacked on one path, and each `umount` takes only the top one, so list again and repeat until none is left.
3. Only then remove the empty `DIRECTORY/m`, then `DIRECTORY/image`, then the empty `DIRECTORY`. Use `rmdir` for the directories, which refuses one that is not empty.

`DIRECTORY` is the `keep-fs-PID-N` directory in the temporary directory. The next campaign names it.

### Campaign gaps

- **What use shows.** Something made or removed an entry directly in the admitted directory. It does not show that it was a test: the compiler and other programs write to `TMPDIR`. It does not show that every test used it. The CI job builds first, so that a step's own compilation does not normally count.
- **Mounts that come and go.** A mount that hides a root and is gone before the campaign ends leaves both paths as they were. Writes to the hiding directory do not count as use, but if the admitted directory was used as well, the campaign passes. The report then says that the mount table changed. It cannot say by whom, so this is not a refusal.
- **Other mount namespaces.** A campaign that makes its own mount namespace can mount there without being seen.
- **Processes that leave the group.** A process that starts its own session or group is not killed, and neither is one of another user, such as a tool the campaign runs under `sudo`. The unmount waits 10 seconds for it and then fails, naming what is left. The crash matrix starts each child in its own group and ends it itself.
- **Btrfs laws.** Keep refuses Btrfs, so no Keep test runs on it.
- **Budget.** Like the other tool-install jobs, this one cannot carry `timeout-minutes`.

## PR Changelog workflow

This section is the execution-profile record for the [PR Changelog workflow](../../.github/workflows/pr-changelog.yml) of flyingrobots/keep#383. It is the only workflow that runs when a pull request description is edited; the Rust CI workflow listens only for GitHub's default `opened`, `synchronize` and `reopened` activities.

| Field | Value |
| --- | --- |
| Command | `cargo test --locked --package xtask --bin xtask changelog`, then `cargo xtask changelog check` with the description, changed paths, head ref, creation time and repositories in the environment. |
| CI stage | The `PR Changelog` job (`pr-changelog`), on `ubuntu-latest`, on `pull_request` `opened`, `edited`, `reopened` and `synchronize`. A newer event for the same pull request cancels a running one. |
| Verdict | Fails only when the pull request changes `CHANGELOG.md` outside a base-repository `release/*` branch and was created at or after the transition cutoff. The section never fails it; an unreadable section is a warning annotation. |
| Coverage guard | [The PR Changelog workflow contract](../../xtask/src/documentation_integrity/workflow_contract/pr_changelog.rs), run by `cargo xtask documentation-integrity-check`, pins the triggers, the job name, read-only permissions, the tooling tests before the check and the description passed only through the environment, and refuses a Rust CI workflow that lists `edited` or adds `pull_request_target`. |
| Budget | `timeout-minutes: 15` on the job, a resource deadline enforced by GitHub Actions. No build cache: the job compiles `xtask` and its `keep` dependency from scratch, which dominates its wall time. |
| Owner | `@flyingrobots`. |
| Artifact destination | The job log: the tooling test results and two `PR Changelog:` lines naming the section kind and what the pull request does to `CHANGELOG.md`. |

Known gaps: the job is not a required status check until the owner marks it one in branch protection; it reads the description at event time, so the release reads each description again and records what it read in `docs/releases/VERSION.release-inputs`; and it has no measured wall-time budget yet.

## Debt and expiry records

A quarantine record contains test identity, first failing build/artifact, owner, issue, admission date, fix-by date two to four weeks later, non-gating diagnostic command and investigated root cause. Its executor preserves the first failure and reports all attempts. Expiry blocks use of the quarantine as an integration exception until fixed or explicitly deleted with displaced risk recorded.

An XFAIL record contains the correct promised outcome, narrowly identified known failure, owner, issue, expiry and a runner that fails on an unexpected pass or an unrelated failure. Quarantine and XFAIL cannot share an undifferentiated allow-failure list. Before such a runner exists, retain the known-failure evidence and report the gap rather than treating `#[ignore]` as implementation.

A risk waiver contains the exact unmet requirement, claim and scope, consequence, evidence attempted, compensating verification, named approving maintainer, linked issue and expiry. The gap table is not a waiver, and authoring an expiry does not constitute approval. Expired records require disposition before integration; retries cannot repair a missing approval or a broken gate.

Quarterly review examines subsystem risk maps, parser targets/corpora, fault matrices and schedule bounds, calibration survivors, quarantine/XFAIL/waiver expiry, coverage archaeology, suite latency, flakes, reruns, repairs and test-deletion decisions. The owner records the review date, findings and next review date. No fabricated zero-flake rate or latency target may replace a missing baseline.
