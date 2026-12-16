# Changelog

All notable changes to Keep will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project intends to follow [Semantic Versioning](https://semver.org/)
after its public API and format compatibility policies are established.

## [Unreleased]

- Add `Keep CI`, one aggregate CI check for the `main` ruleset to require (#465). The new `keep-ci` job needs every other job of `.github/workflows/ci.yml` directly, runs with `if: ${{ always() }}`, and fails unless `toJSON(needs)` is a non-empty set in which every result is `success`, so a failed, cancelled or skipped job, or an empty dependency set, fails it; GitHub would otherwise count a skipped check as passing. A new workflow contract, `xtask/src/documentation_integrity/workflow_contract/aggregate_gate.rs`, run by `cargo xtask documentation-integrity-check`, reads the parsed workflow and refuses it when any other job is missing from the gate's `needs`, the gate loses `always()`, the gate or a job it needs tolerates failure, or the all-success check changes. Calibration runs on the pull request showed the gate failing for a failed, a skipped and a cancelled upstream job. The ruleset still requires nothing; adding `Keep CI` to `proteckt` is an owner step after merge. The [enforcement profile](docs/testing/enforcement.md#aggregate-ci-gate) records the gate. Workflow, tooling and documentation only; no product change.

- Index the reference store's chunks and blob layouts in balanced trees of individually boxed nodes, so commit allocates nothing per unique chunk and every lookup stays logarithmic. Staging now builds its set of new chunks from the nodes of `OrderedNodeTree`, an AVL tree in safe Rust, and `StagedBlob::commit` moves those nodes into the store's chunk index after validation, dropping the ones whose identity the store already holds (their bytes were already compared equal). Before, the commit moved every staged chunk into one store-wide `BTreeMap`, allocating one new entry per unique chunk on stage + commit and on `copy_layout` alike: 24,280, 91,224 and 356,472 bytes at 221, 893 and 3,561 unique chunks (16, 64 and 256 MiB of unique deterministic bytes). The law `committing_staged_work_allocates_a_constant_independent_of_unique_chunk_count` in `tests/reference_commit_memory.rs` measures `StagedBlob::commit` into the empty store that did the staging at 1,808 bytes at all three sizes and bounds it at 4,096; it does not run `copy_layout` or commit into a populated store. The misindex check no longer scans every blob on each commit: `BlobLayoutIndex` keeps the (blob, layout) pairs indexed both ways. Operation-count laws hold every chunk-index descent to 3/2 · ceil(log2(N + 1)) node visits and the misindex blob lookup to 3 · ceil(log2(B + 1)) across 10,000 one-chunk commits. A one-chunk commit retains 546 bytes against 899 on `main` under the same harness (`tests/reference_commit_retention.rs`). The release benchmark `benches/reference_commits.rs` (100,000 one-chunk commits) took 446.5 ms and 453.3 ms on this branch and 2.059 min and 2.568 min on `main` (`56db0407`), in two alternating runs in the same session on one Apple M1 Pro. An interim generation chain of adopted staged maps, reviewed on this branch, was rejected for O(G log n) lookups and higher retained memory; it never reached `main`. Private-state laws show that a commit publishes exactly the staged chunks, that already-held chunks add no entry, that a publish-time conflicting chunk refuses without changing the index, and that an index of 200,000 chunks drops without exhausting the stack. The colocated [rationale](src/adapters/reference/rationale.md) records the structure and its measured costs. Refusal, atomicity, commit into another store, deduplication and capacity accounting are unchanged. `StagedBlob::pending_chunk_count` is now `const`; no other public API, format, identity or durability change (#449, #459).

- Admit layout entries one at a time while staging (#447). `ReferenceStore::stage` and `stage_bounded` no longer collect every detector span into a `Vec<ChunkSpan>` (56 bytes a slot, held at one and a half times its capacity while it grew) and convert it afterwards: each span is pushed, as it is cut, into a new crate-internal `LayoutAdmission` (`src/layout/layout_admission.rs`) whose entry list becomes the staged layout's. `AdmittedLayout::from_spans` checks the span count against the entry limit first, as before, then admits through the same type. Refusals are unchanged in value and order: admission defers the newest entry's profile-length and end checks until the next push or `finish`, because only then is it known whether the entry is final, and records the first refusal so that the target's cardinality refusal still takes precedence; the entry limit still refuses the first excess span before its bytes are staged. A successful admission compacts the entry list to its exact length, copying it once when it carries growth slack. Laws: `incremental_admission_refuses_exactly_as_batch_validation` compares streaming and counted admission with the retained batch algorithm over 20,000 fixed-seed generated sequences (gaps, overlaps, zero and out-of-profile lengths, offsets near `u64::MAX`, wrong and empty targets, entry limits of zero, one, the count less one, the count and the protocol maximum), on the exact typed refusal or the admitted entries, canonical record bytes and layout identity, requires a witness for every reachable outcome, and reduces a disagreement to a minimal counterexample; six specified examples pin the order of checks and the entry-limit refusal inside `push`. `staging_high_water_grows_by_at_most_the_entry_list_growth_over_its_capacity` stages 64, 65, 512 and 513 deduplicated chunks and bounds the rise in high water by 48 × 1.5 bytes per slot of the entry list's added capacity (the chunk count rounded up to a power of two), the issue's safe-state bound. Before the change, 512 chunks raised it by 37,632 bytes against 33,280 admitted. The bound is per slot of capacity, not per chunk: just past a power of two (513 chunks, capacity 1,024) the list still holds about three entries' worth of bytes per chunk, until #448 stores entries in blocks. With `working-memory-meter` (release build, Apple M1 Pro, 4,096 fully deduplicated chunks of a repeated 16,753-byte block) staging's working high water fell from 622,961 to 426,353 bytes, a decrease of 196,608, and no measured count regressed. With allocation-counter on the same input, staging's peak fell from 622,961 to 573,809 bytes and its total allocation from 934,033 to 671,921 bytes; what it retains is unchanged at 196,608. Peak minus retained still grows with the chunk count, because the entry list still doubles until #448 stores it in blocks. The existing ingestion refusal laws and golden layout fixtures pass unchanged. `IngestionAllocation::LayoutSpans` now names the per-entry reservation. No public API, identity, encoding, verification or durability change.

- Make `documentation_integrity::tests::fixed_policy_replacement_during_tool_execution_is_refused` independent of host load (#462). The test cloned the whole repository, all 2,261 tracked files and the full history, through `run_git`, whose fixture Git process had a 120-second deadline. On a host running a parallel workspace build and the debug workspace suite, that clone took 115 s, 138 s and 41 s on three successive runs, and the 138 s run failed with `repository Git fixture process exceeded its 120s deadline`. The test now tracks only the eight files the fixed-policy admission reads, copied from the workspace into a fresh repository, so it no longer clones the repository at all; under the same load it passed 10 runs in a row, each in under 0.4 s. The 120-second `run_git` deadline stays, as `xtask/tests/process_policy_contract.rs` requires: it now bounds a fixed `git init` and `git add` of eight files rather than work that grew with the repository, so it stops a hung Git and no longer measures host speed. No other test clones the repository; the other `run_git` callers already build small `git init` fixtures. The test still asserts exactly `DocumentationError::RepositoryFileChanged` for the replaced lock, and with a no-op hook in place of the replacement that assertion fails. Tests only; no product, format or API change.

- Cut required CI wall time without dropping coverage (#460). The Linux debug and release suites now run as the parallel jobs `Rust debug tests` and `Rust release tests` beside `Rust quality gates`, and the macOS work runs as four parallel jobs: `Native macOS storage` (default APFS, debug), `Native macOS storage (release)`, `Native macOS storage (case-sensitive APFS)` (the debug suite) and `Native macOS storage (case-sensitive APFS recovery)` (the reattachment law and the crash matrix, on their own image). Every job that compiles Rust restores the Cargo registry and compiled dependencies through `actions/cache` pinned to v6.1.0, keyed on the job, profile, runner and the hash of `Cargo.lock` and `rust-toolchain.toml`, with no fallback key; the [admission record](docs/dependencies/actions-cache-6.1.0.md) explains why the cache cannot change a verdict. The workspace compiles `blake3` at `opt-level = 3` in the development profile, because its unoptimized pure-Rust compression dominated the debug suite; Keep's own crates stay unoptimized and debug assertions and overflow checks stay on. A new workflow contract, the test-command inventory, refuses a workflow in which any `cargo` command of the pre-split workflow (main at 7495d7a0, after the large-input lane merged) does not run exactly once in the same profile on the same runner and APFS variant, and the tool-install contract now covers the two new Linux jobs and admits only the reviewed cache step. Timings before and after are in the [enforcement profile](docs/testing/enforcement.md#ci-job-layout-and-budgets). No test, threshold, profile, feature combination or filesystem variant was removed.

- Add the large-input lane: the allocation laws at sizes too large for the default suite, in release on hosted Linux. The `Large-input release lane` CI job runs `tests/large_input_lane.rs`, selected by one switch, the new test-only `large-input-lane` cargo feature, through a `required-features` target; without the feature an unfiltered run leaves the target out silently and naming it is an error that names the feature, so it never reports zero passing tests, and in a debug build each lane law is ignored with the lane command as its reason. The release test steps of the `Rust quality gates` and `Native macOS storage` jobs now name every other feature instead of `--all-features`, so only the lane job runs the lane; `xtask/tests/release_feature_list_contract.rs` derives those lists from the member manifests and fails when a feature goes untested or the lane feature returns. The law bodies of `tests/transfer_pipeline_allocation_bound.rs` and `tests/streaming_cdc_memory.rs` move into `tests/support/`, parameterized by size, so the default targets keep their names, sizes, bytes and bounds while the lane runs read-to-write, copy-to-write transient and retained, and the caller-owned copy loop control at 64 and 256 MiB, and the detector law at 256 MiB and 1 GiB of pseudo-random input fed in 1 MiB pieces and at 1 GiB of a high-chunk-count family (62,987 repetitions of a 17,047-byte block, each one chunk). The inputs stream without allocating, and the family's seed and block length are committed fixtures that refuse if the detector's first cut moves. The copy transient law stays off at 1 GiB, where it measures 628,136 bytes and #422 retires it. The job's deadlines are enforced by `timeout-minutes`, its budget, measurements and owner are recorded in [the enforcement profile](docs/testing/enforcement.md#large-input-release-lane), and [pipeline.md](docs/architecture/content-store/pipeline.md#the-large-input-lane) says how #422 and #423 add their laws with one `lane_law!` line. An `xtask` contract test pins the job and the manifest gate. Tests, CI and documentation only; no product code, format, identity or public API change (#450).

- Add `working-memory-meter`, a dev-only workspace crate that reports an operation's heap working memory: the highest total of bytes in blocks the operation allocated, live at once and freed before it returns. It reports this separately from the bytes the operation retains. A buffer freed early and a buffer overlapping the peak both count in full while live, and retained blocks are never subtracted from the transient, which are the two blind spots of the peak-minus-retained metric that `allocation-counter` laws use. The crate is a `GlobalAlloc` wrapper over `System` that records `(address, size, kind)` events from the measuring thread into a log allocated before recording. It never allocates on the hot path. A reallocation is analysed as alloc(new) then free(old) on every allocator. A report gives the working high water with its event and the largest transient blocks live there, retained bytes, live high water, preexisting bytes freed and one row per phase. The meter refuses rather than approximate, with typed `MeterRefusal` variants for log overflow, nested measurement, an inconsistent free, a block freed on an unrecorded thread and byte-count overflow. It is Keep's second admitted unsafe boundary: [its rationale](working-memory-meter/rationale.md) records the decision, [its README](working-memory-meter/README.md) states the invariants, and `docs/Rust Standards.md` lists the admission. The calibration laws were RED against a deliberately wrong counter-style meter, and each other law was RED under a targeted mutation. A cross-check binary pins the meter's live high water to `allocation-counter`'s `bytes_max` for one workload, 43,000 bytes. A generated differential law compares the meter with an independent model over three fixed seeds. Further laws cover zeroed allocations, every typed refusal and the guard that stops recording when a measured operation unwinds. Each was RED under a targeted mutation. The laws are calibration evidence only. The workspace lint table now sets `unsafe_code = "forbid"` instead of `"deny"`. No `allow`, `expect` or `cfg_attr` in source can lower it, so the compiler refuses unsafe code in every crate that inherits the workspace lints. The two admitted crates, `repository-process-spawn` and `working-memory-meter`, each carry a copy of the workspace lint tables that differs only in `unsafe_code = "allow"`. The new structural contract `xtask/tests/unsafe_admission_contract.rs` takes the member list from `cargo metadata` `workspace_members`. That list includes members Cargo adds implicitly through in-workspace path dependencies. The contract parses every manifest with the admitted `toml` dev-dependency and checks four things. Every other member inherits the workspace lints. The two copies match the workspace tables. Every member of the separate fuzz workspace forbids `unsafe_code`. `cargo metadata` shows no dependency on the meter except as a dev-dependency. No product test links the meter yet, and the existing allocation laws are unchanged (#443).

- Read layout entries through a view that does not promise contiguity. The new `LayoutEntries<'_>`, returned by the additive `AdmittedLayout::entry_view()`, offers `len`, `is_empty`, `get` (by value, `None` past the end), `iter` (exact-size, double-ended and fused, yielding entries by value) and `partition_point_by_offset`, and performs no I/O or allocation. Every in-repository caller of `AdmittedLayout::entries()` now uses it: authenticated reads, profile replay, blob and closure verification, the reference store's publication checks, the layout record encoder, the benchmark crate and the tests. `entries()` still exists and is `#[deprecated]`, so with warnings denied any new use fails clippy; the law `entry_view_agrees_with_the_entry_slice` holds the two accessors equal over generated layouts, including every bound of `get`, interleaved iteration from both ends and `nth` from both ends. Range planning now finds its interval by binary search over entry offsets, and a new law holds its plans equal to a linear overlap scan at every entry boundary; for every admitted layout the plans and the `OutOfBounds` refusal are unchanged, and the unreachable `EntryIndexOverflow` is no longer produced. [ADR-0015](docs/adr/0015-segmented-admitted-layout-entries.md) records why a contiguous entry array built from a one-pass stream needs a second live copy of the entries, so `entries() -> &[LayoutEntry]` cannot survive the size-independent working-memory requirement of #422, the alternatives rejected, the migration, and that the removal lands in #448 with a `BREAKING CHANGE` footer. No identity, encoding, verification, refusal or admissible-input change (#446).

- Clear the `cargo deny` warnings in the main and fuzz workspaces; both CI commands now print no warnings. Both lockfiles move four transitive packages of the `cap-std` graph whose new releases only widen their `windows-sys` requirement (`fs-set-times` 0.20.4, `io-extras` 0.19.1, `io-lifetimes` 3.0.2, `winx` 0.36.5), so `windows-sys` resolves to the single 0.61.2 already selected by `rustix` and the capability crates, and `windows-sys` 0.59.0 and 0.60.2 leave with the `windows-targets` packages. The remaining duplicate, `io-lifetimes` 2.0.4, which `fs-set-times` 0.20.4 still requires, is admitted by a version-scoped `[bans] skip` entry naming both pullers; `multiple-versions` stays `"warn"`. The shared policy sets `unused-license-exception = "allow"`, because `foldhash` reaches only the main workspace and `libfuzzer-sys` only the fuzz workspace; every exception still names an exact version, and the `winx` exception moves to 0.36.5. Because cargo-deny no longer reports unused exceptions, a contract law in `xtask/tests/dependency_policy_contract.rs` requires every exception's `crate@version` to appear in `Cargo.lock` or `fuzz/Cargo.lock`. The policy laws read `deny.toml` and both lockfiles as parsed TOML through a new `toml` 1.2.3 dev-dependency of `xtask` (default features off; `std`, `parse` and `serde`; [admission](docs/dependencies/toml-1.2.3.md)), so a comment, quoting style or line layout cannot satisfy or evade them. The [cap-std admission](docs/dependencies/cap-std-4.0.3-and-cap-fs-ext-4.0.3.md) records the package comparison. Dependency policy, test and lockfiles only; no Keep source, format, identity or durability change (#424).

- Derive the layout identity of staged work without materializing the canonical record (#445). `ReferenceStore::stage` and `stage_bounded` called `encode_record()` only to hash the 176 + 44 × N byte record (up to 46,137,520 bytes) and drop it. A new emitter (`src/adapters/layout_record_emitter.rs`) owns the record's byte order and feeds either a `Vec` (the unchanged `encode_record`) or a streaming sink (`src/adapters/layout_identity_hasher.rs`) that updates the checksum and identity BLAKE3 states together, then hands the finished checksum to the identity state. The checksum and identity preimages are now each defined once, as a prefix state and a finishing suffix, in `layout_record_format.rs`. Identity, record bytes and every fixture are unchanged. Laws: the streaming identity equals the materialized record's identity over 0, 1, 2, 3, 17, 1,023, 1,024 and 1,025 entries and 64 fixed-seed generated layouts; deriving the identity of a 1,048,576-entry layout allocates nothing (it allocated 46,137,520 bytes before); a reversed-entry stream names a different identity. Staging 64, 256 and 1,024 chunks now allocates exactly 2,992, 11,440 and 45,232 fewer bytes in total (176 + 44 × N) and one fewer block; the peak at those sizes is unchanged because the record was not the peak there. No public API changes.

- Report why a durability crash child died before readiness. The parent used to say only `cannot read crash-child readiness: failed to fill whole buffer`; the child's cause reached the terminal through its inherited standard error but no error carried it, and a child that closed its connection before writing the cause was killed before it could. `xtask/src/durability_crash_matrix/` now pipes the child's standard error into a reader started at spawn that keeps the last 16,384 bytes and counts the rest, waits until the existing ten-second deadline for a child that failed readiness to exit by itself, then kills its process group as before. The new `ChildNotReady` error keeps the readiness error as its source and carries the exit code or signal and the standard-error tail, marked as truncated when earlier output was discarded. On macOS with `TMPDIR` under `/var/folders`, `cargo xtask durability-crash-matrix --case KEEP-CRASH-001 before` now ends with `the child exited with code 1; its standard error was: Error: ... initialization platform admission failed`. Four laws in `process/tests.rs` drive the harness with `/bin/sh` children in a cleared environment: exit before connecting, close the connection then exit, linger after closing until the deadline kills it, and write 1 MiB to standard error. These laws put their readiness sockets under `/tmp`, so a long `TMPDIR` cannot push the path past the Unix socket length limit. A stderr capture that cannot start now reports both its error and the reaped child's exit. A reap failure and a stderr-reader failure each stay reachable through `Error::source`. Passing crash cases stay silent. Collecting stderr waits at most 5 seconds after the process group is killed, so a process outside the group that still holds the child's stderr now fails even a run whose child reached readiness, instead of hanging it. Repository tooling only; no product, format or API change (#426).

- Define the Keep Architecture Witness, the record `keep.architecture.witness` version `1.0.0`: what one run of the import-direction check examined (the checked commit and whether the tree matched it, the checker version, the mechanism and its rule version, the governed modules, the violations, the exceptions used and the known enforcement limitations) and the digest of the policy it was held to. An exception used carries the fields of the architectural exception register under the register's names (`file`, `name`, `owner`, `retirement_issue`, `approving_adr`); the register's rationale is not carried. The [format page](docs/formats/architecture-witness/README.md) specifies the members, a canonical JSON profile scoped to this record (`keep.architecture.witness.json/v1`: objects, arrays, strings and unsigned integers only, no whitespace, members in UTF-16 code unit order, array items in UTF-8 byte order, `\"` and `\\` as the only escapes a valid witness contains), the control characters no string may hold (U+0000 to U+001F and U+007F to U+009F), a size bound of 61,440 bytes, and the policy digest as BLAKE3 over a domain-separated, length-prefixed binary preimage (`keep.architecture.policy/v1`), never over JSON. The preimage covers the mechanism and rule version, the source prefix, the crate root file, the adapter module, the governed modules, the exception register and its ceiling, and the resolver's seven bounds, among them the use-tree group depth and the inline module depth; a law shows that a comment in `src/layout` leaves the digest unchanged. `xtask` gains the typed record with checked constructors, a hand-written encoder, and a strict decoder that refuses trailing bytes, whitespace, duplicate, unordered, unknown and missing members, every noncanonical number and string spelling, unsorted arrays and out-of-bounds sizes, each with a typed error. A witness is built from the policy itself and refuses an exception the policy's register does not hold. `conformance/architecture-witness/v1` holds four golden witnesses and two policy preimages with their digests, built by hand and checked with `b3sum`; the decoder has a fuzz target seeded with them. A JSON Schema in the form a Parley-vous command declares describes the result line that carries a witness. A law holds every keyword it uses to the decoder's constants, and `cargo xtask documentation-integrity-check` validates it with `ajv` 8.20.0 (Draft 2020-12, strict), pinned in `scripts/documentation-tools` and run through `keep-witness-schema.mjs`, a small adapter that wires Ajv to files and gives a rejection, a schema that does not compile and an unreadable fixture separate exit codes, which Rust types; `AGENTS.md` now permits JavaScript solely as such documentation-tooling glue under `scripts/documentation-tools/`, with no application logic, policy or custom validation: the golden witnesses inside result lines must validate, fixtures that break one constraint and the bare witnesses must not, and seven fixtures that the schema accepts and the decoder refuses document where the two differ. This is a definition only: nothing emits a witness, `cargo xtask source-structure-check` prints and exits as before, and no Rust dependency is added. The profile is not Keep's general canonical JSON profile; the [rationale](docs/formats/architecture-witness/rationale.md) says what generalizing it would take (#282).

- Measure the transfer pipeline's allocation and timing against a caller-owned copy loop. This is evidence and measurement infrastructure; it does not close #72. The size-independent transient-allocation requirement is not met: copy-to-write's transient stayed under 393,216 bytes from 1 to 256 MiB but reached 628,136 bytes in one release measurement at 1 GiB, and peak minus retained cannot detect a whole-blob buffer freed before staging (#422). `tests/transfer_pipeline_allocation_bound.rs` runs at 1, 4 and 16 MiB. Read-to-write allocates nothing beyond the sink. At those sizes, copy-to-write's transient allocation stays under 393,216 bytes, and what it retains stays under the blob plus its length over 256 plus 4,096 bytes. Seven deliberately broken pipelines calibrate these laws. The new `keep-transfer-pipeline-samples` binary and `scripts/transfer_pipeline_samples.sh` time five alternating runs against a same-run baseline. They report p50, p90, p99 and maximum of elapsed time and, separately, process CPU time. The original raw samples are committed and pinned by digest, and a law recomputes the committed summary from them byte for byte. The sample-file parser charges line ends at their raw byte length, so a CRLF file cut by its byte bound is refused rather than admitted truncated, and the new `transfer_samples` fuzz target drives it under a fuzzer-chosen bound. At `d3eb21fe` on one Apple M1 Pro, no regression was observed. No tolerance is declared, and no CPU improvement is claimed, per the [owner's ruling](https://github.com/flyingrobots/keep/issues/72#issuecomment-7762503936). The [pipeline page](docs/architecture/content-store/pipeline.md) and the [evidence record](docs/audits/pr-landing-evidence/316/README.md) hold the bounds, method, results and calibration. `ROADMAP.md` now says the pipeline code is on `main` and T-24.3 stays open with #72. Tests, a benchmark harness and documentation only; no product code, public API, format, durability or recovery change (#72).

- Compare generated read histories across both store adapters. The new target `tests/differential_read_histories.rs` applies one generated history of 384 read operations, through `ContentReads` alone, to a `ReferenceStore` and to a `DurableSnapshot` that hold the same generated contents, on Linux and macOS, and requires every contractually observable result to agree: the membership answer, every byte the output accepted, the number of times the output was flushed, the receipt fields both adapters promise, and each refusal as a typed class with its payload (absent blob, absent layout, range out of bounds, stalled output, failed output). Neither adapter is the oracle: a disagreement reports both observations, the first divergent step by index and a reduced reproducing history, and an error outside the shared classes fails the law even when both adapters return it. Three constant seeds each generate five stored and four absent contents. Every history asks each of the five methods about every stored content, every absent content and both near-miss forms of every stored content, visits 171 combinations of method, identity class, range class and output behaviour, and spends its remaining steps on reads that complete over stored bytes; the generator and reducer are in-repository code with no new dependency. Eighteen specified examples state what the adapters must agree on, and six fault-detection laws show the comparison fails on a seeded fault and reduces it to one step. The comparison list and its exclusions are in the target's module documentation and in `docs/architecture/content-store/README.md`. The durable store is populated by the shared test builder, so only reads are differential; write histories stay with #274. The adapters agree on `main`. Tests and documentation only: no product behavior, format, identity or API changes (#273).

- Show that pinning a durable snapshot refuses a corrupt chunk that no read selects. The new laws in `tests/golden_file_worldline/durable_unselected_corruption_laws.rs` build a store with two single-chunk blobs in one segment, alter the chunk of blob B, and pin before reading blob A only. A flipped payload byte refuses the pin with `SegmentReadError::RecordDecode` and the exact `ChecksumMismatch`; a payload rewritten under a recomputed record checksum refuses it with `SegmentReadError::RecordAdmission` and the exact `ChunkIdentityMismatch`; each with the altered record first and later in the segment, and with no byte of blob A written. The same store uncorrupted pins and reads blob A. Linux and macOS only. Tests only; no behaviour, format or API changes (#343).

- Read capability evidence outside block comments. The capability-evidence check accepted a law whose `mod` or `#[path]` declaration, or whose `#[test]` function, sat inside a `/* ... */` comment, so a required capability kept evidence after its law stopped compiling. Both scanners now read a view of the file with block comments blanked: comments nest, newlines are kept, and `/*` inside a `//` comment, an ordinary or raw string, or a character literal opens nothing. An unterminated comment blanks the rest of the file, which can only refuse (#361, review of #418).

- Read capability evidence outside string and character literals. A law file whose string fixture held `#[test]` followed by `fn <law>(`, or a test crate whose fixture held a `mod` line, still counted as evidence after the real test or declaration was gone. The scanners now read a code-only view in which literal contents are blanked as well, with every line kept at its source width. A `#[path]` value is located in that view and read from the same characters of the source (Codex review of #418).

- Say "numbered ADR with a descriptive slug" wherever the contribution guide, the pull request template and the documentation standards said "slugged ADR". The filename rule in `docs/adr/README.md` already required `NNNN-descriptive-slug.md`; the older wording could be read as permitting a slug with no number. Wording only.

- Move `blake3` from 1.8.7 to 1.8.9 in both the workspace and `fuzz` lockfiles (#387). Identity output is unchanged: the committed vectors and the independent `b3sum` cross-check are the evidence. The move brings in `constant_time_eq` 0.6.2, which compares `blake3::Hash` values with its own inline assembly on x86, x86_64 and aarch64, and adds `rustversion` 1.0.23 as a build dependency. The renamed [BLAKE3 1.8.9 dependency admission](docs/dependencies/blake3-1.8.9.md) reviews both.

- Pin `taiki-e/install-action` at v2.90.18 (#417) and `actions/setup-node` at v7.2.0 (#385) in CI, and move the workflow contract's reviewed pins and the [CI-installed tool record](docs/dependencies/ci-installed-tools.md) to the same commits.

- Clarify ADR-0010 without changing a rule: it now lists every amendment (2026-10-28, 2026-11-03, 2026-11-04, 2026-11-05 and this 2026-12-05 wording pass) and what each changed, dates its Context section to the day it was written, states the format and expectation that ship on main, says a retention-head expectation is an example rather than a feature, and rewords the "before the first release" deadlines for #205 and #221 as "no later than the first release" (#320).

- Add the macOS APFS requirement row `KEEP-PLATFORM-001` to the [store requirement ledger](docs/formats/store/requirements.md#platform-admission) and tick roadmap task T-41.1. The row names the laws and the `Native macOS storage` steps that run them on default and case-sensitive APFS, and states what hosted macOS does not run: `xtask` tests (#339), release-profile tests on case-sensitive APFS, the reattachment law on default APFS, and power loss. It carries the platform obligation of retired `KEEP-RECOVERY-003`. Documentation only; no code, format or workflow changes (#331).

- Give `KEEP-RECONSTRUCT-008` evidence that exists and can fail. Its row cited `src/reference/store_tests.rs`, a file that never existed. Four new laws now back it. In the reference store, `automatic_selection_takes_the_lowest_canonical_layout_of_a_blob` commits a second, structurally valid layout of 262,145 zero bytes beside the profile's own and requires automatic selection to use the lower canonical `LayoutId`, the rule the requirement's README states; `an_exact_request_for_the_other_committed_layout_never_uses_the_selected_one` requires each exact request to use the layout it names; and `an_exact_request_for_an_absent_layout_of_a_present_blob_is_refused` requires `LayoutMissing` naming the request, with nothing written. These are in-crate, in `src/adapters/reference/layout_selection_law_tests.rs`, because the public staging path gives one blob exactly one layout. In the durable store, `an_exact_durable_request_for_an_absent_layout_of_a_present_blob_is_refused` in `tests/golden_file_worldline/durable_layout_selection_laws.rs` requires the same refusal through the public API while every chunk of the absent layout is present. Durable automatic selection over two layouts is not exercised: it chooses among retained anchors, snapshot admission verifies each retained closure against the single registered profile, and that profile admits one layout per blob. Each law failed against a mutant of the selection (reversed order, fallback on absence, exact request routed through automatic selection). Tests and one requirement row only; no behaviour, format or API changes (#310).

- Make the Golden File Worldline capability `keep.verification.precise-refusal/v1` `required`, owned by #361 instead of #20. New laws in `tests/golden_file_worldline/durable_verification_laws.rs` and `durable_verification_contradiction.rs` drive `FilesystemCatalogSnapshot::load_for_verification` and `verify_blob` over the Worldline store holding state A and state B: both verify at every supported blob depth; a flipped payload byte refuses the whole store as `Corrupt` for the published catalog, for state A and for state B whose own chunk is intact, with the segment digest, record offset and both record checksums kept in the source; a correctly framed layout claiming state A over other bytes is `Corrupt` for state A's `BlobId` with the expected and observed `BlobId`s while state B verifies; a removed segment is `Missing` naming its digest; an unsupported depth is `Unsupported` with the exact supported set; and after each refusal every file in the store is byte-identical. `Ambiguous` is evidenced at the observation port by `exhausted_collection_reports_exact_conflicting_candidates` and, for the Worldline store, by `a_moving_worldline_view_refuses_as_ambiguous_with_both_observed_coordinates` in `tests/golden_file_worldline/durable_verification_view_law.rs`, which replays real `HEAD` and `retention/HEAD` coordinates at the observation port. A new table, `conformance/golden-file-worldline/v1/capability-evidence.tsv`, names the laws that evidence a required capability, and `cargo xtask conformance-check` now refuses evidence for a capability that is not `required` and evidence naming a `#[test]` function its file does not define, and evidence in a file its test crate does not declare as a module, a text-level check; moving this capability back to `declared-future`, deleting one of its laws, or removing its module's `mod` line fails it. The seven capabilities required before #361 are each bound to laws of their own claim; `keep.content.exact-public-read/v1` moves from the reference store scenario to durable-store read and refusal laws. The capability does not claim per-field corruption coverage, which stays with #115, so ROADMAP T-21.2 stays open. Tests, tooling, corpus and documentation only: no product behaviour, format or public API changes (#361).

- Apply the dependency policy check to every workspace member. CI ran `cargo deny check` at the root, which checks only the `keep` package's graph, so `xtask` and the benchmark crate were unchecked; it now runs `cargo deny --workspace check`. The wider check reported three findings, none admitted by loosening policy: the path dependencies on `keep` and `repository-process-spawn` in `xtask` and `keep-benchmark` now name `version = "=0.0.0"` instead of a wildcard, and `foldhash` 0.2.0 (Zlib, reached only through `xtask`'s `yaml-rust2`) is admitted by a package- and version-scoped exception recorded in [docs/dependencies/foldhash-0.2.0.md](docs/dependencies/foldhash-0.2.0.md). Two contract laws in `xtask/tests/dependency_policy_contract.rs` hold the workflow step and the exception. A non-optional Zlib crate added to `xtask` fails the new check and passes the old one (cargo-deny 0.18.9, recorded in the pull request). Tooling and policy only; no product behaviour changes (#378).

- Report a marker mismatch that store initialization finds while resuming as a typed refusal (#256). Resume reopens `FORMAT.next` after the locked classification, because the root can change in between. From the marker-linked prefix it also reverifies `FORMAT` beside it: a demonstrated disagreement at either name, such as a directory, a wrong length or noncanonical bytes, was reported as `StoreInitializationError::Io` at `ObservePrefix` with an `InvalidData` payload, and a symbolic link as that `Io` with `ELOOP`; each is now `StoreInitializationRefusal::MarkerLinkMismatch`, the rule that classification applies (#248). From the marker-staged, reader-fence and directory prefixes the same kinds of damage to `FORMAT.next` were the same `Io`; a stage that is not a regular file is now `WrongKind`, and one that is not exactly the canonical marker is `MarkerStageMismatch` with expected and observed lengths, as observation names them. A check the filesystem failed, or a stage that vanished, stays the I/O failure at `ObservePrefix` with its source. Every outcome still returns before any later phase and mutates nothing. No format, public type, error kind of an I/O failure, phase order or recovery decision changes.

- Decide where canonical layout identity is derived, in the new [ADR-0013](docs/adr/0013-canonical-layout-format-layer.md). The canonical layout format layer is a private submodule of the core layout module, `src/layout/canonical_record/`: the format constants, the record length and checksum, `calculate_layout_id`, the record encoder, `CanonicalLayoutRecord` and `LayoutEncodeError` move there, and `BlobId::encode_binary` with its constants moves to `src/blob`, because bytes that enter an identity preimage are emitted by the concept's core module. The decoder, `LayoutDecodePolicy`, `LayoutDecodeError`, the `LayoutId` codecs and `BlobId::parse_binary` stay in `src/adapters`; `layout` and `blob` become governed modules of the import-direction law; no trusted constructor widens; and the five production sites that encode a record only to keep its identity call one identity operation. Pull request #253 is withdrawn. The identity-envelope version is separate from the record's `format_version`, and the [layout specification](docs/formats/flat-chunk-layout-v1/README.md#canonical-layoutid) now says so, with the commitment that codec `1` fixes `format_version` at `1`. The record amends ADR-0004 and ADR-0002, which each gain a reference to it, and the two investigations it settles point to it. It states what is not yet established, including that governing the two modules passes `cargo xtask source-structure-check` today but fails 57 of the law's 135 fixture tests until the fixtures follow. Documentation only: no code moves here, and no byte, identity, format or public path changes (#286, #290, #300).

- Map which adapter laws can be stated backend-neutrally. The new [adapter law map](docs/architecture/content-store/adapter-law-map.md) takes the six areas of the ruling of 2026-12-05 (canonical identity equivalence, interruption recovery, corruption detection, staging semantics, retention semantics, refusal consistency) and, at commit `99f8084e`, inventories the laws each adapter has today by test and file, the port each needs, and whether a neutral statement exists, could exist with the present ports, needs a port capability, or belongs to the adapter's own contract. It finds that no area is fully neutral, that the reference store can never exercise process-death recovery, retention or durability, that no durable type implements `ContentStaging`, that read receipts expose no identity, and that no port can alter stored bytes. It defines "certified" as a named suite version passed at a named commit and lists what that does not assert. Documentation only; no law is written and no port is designed (#271).

- Publish the content-store read laws for adapters outside the crate. The new `adapter-conformance` feature adds the namespace `keep::conformance`, which holds one module per law family, and in it `keep::conformance::read_laws`: `reconstructs_exactly`, `ranges_exactly` and `absence_refuses`, the `RefusalOracle` an adapter names its own refusals with, and `READ_LAW_SUITE_VERSION` (1), the version of the read family alone. Each law returns a `ReadLawViolation` instead of panicking; it names the `ReadLaw` and carries a `ReadLawObservation` with the expected and observed state and the adapter's own errors and receipts, carried verbatim. The suite adds no stored bytes to a violation, and the message prints no identity, receipt or adapter error; `Debug` prints every field. The laws take `ByteRange` values, and `ranges_exactly` refuses a fixture with no ranges or with a range outside the expected content as a `ReadLawFixtureDefect`. The enums and their variants with fields are `#[non_exhaustive]`. The feature is additive: with it off the library is unchanged, and with it on identity, encoding, verification and durability are unchanged. No crate-private constructor became public. The reference store and the durable snapshot run the published functions in place of the crate-private `src/store/port_laws.rs`, which is removed, and the library test list is unchanged. `tests/read_law_conformance.rs`, which Cargo builds only with the feature, runs the laws from outside the crate against the reference store, a durable snapshot on Linux and macOS, and an adapter with its own types that produces every violation when made wrong in one way at a time. A pass means "passed suite version 1 of the read laws" for the caller's fixtures and no more; [Hold an adapter to the read laws](docs/architecture/content-store/read-laws.md) lists what it does not show, including nine wrong adapters that pass version 1. Staging laws stay with #272 and the wider conformance laws with #271 (#270).

- Install `b3sum` in the `quality` CI job from the upstream BLAKE3 1.8.5 release asset `b3sum_linux_x64_bin`, checked against a SHA-256 held in `ci.yml` and in the tool-install contract (#241). It replaces the `taiki-e/install-action` and QuickInstall path, whose signing key was unreviewed and whose digest this repository did not hold. The contract refuses a changed digest, URL, version or command, a missing or repeated step, and an install action in that job; `docs/dependencies/ci-installed-tools.md` records the source, the digest and how to update them.

- Move xtask off serde, serde_core and serde_derive 1.0.229, which crates.io yanked, to 1.0.230, and off serde_json 1.0.154 to 1.0.157. serde_json 1.0.154 is affected by RUSTSEC-2026-0649 and RUSTSEC-2026-0650 (fixed in 1.0.157) and RUSTSEC-2026-0659 (fixed in 1.0.156), so 1.0.157 is the lowest version clear of all three. The workspace `Cargo.lock` and the separate `fuzz/Cargo.lock` both resolve these crates and both change; the dependency admission record is renamed to `docs/dependencies/serde-and-serde-json-1.0.230-1.0.157.md` (#413).

- Record which version the layout identity preimage binds, in `docs/architecture/layout-identity-preimage-version.md` (#300). `calculate_layout_id` hashes `FORMAT_VERSION`, the record format version, as the envelope integer, while the binary coordinate fills its `identity_version` from a separate `IDENTITY_VERSION`; the specification writes the literal `u16be(1)` for both. Changing the record format version alone would re-identify every layout by three routes (the envelope integer, the version in the record header, and the record checksum, which also hashes it), and the decoder would refuse existing version-1 records unless a frozen decoder is kept, so splitting the constants would not prevent it. A scratch recomputation reproduced the golden digests and showed that changing the envelope integer or the header version each moves them. The page lists four options and one open question for the owner; no code, constant, preimage or identity changes.

- Establish whether `ContentReads::ReconstructionError` can be renamed. The new [rename feasibility finding](docs/architecture/content-store/reconstruction-error-rename.md) records, at commit `b45142ae`, the eight code lines that declare, bind or project the associated type; that the trait is public and unsealed, so a rename breaks outside implementors and callers; that stable Rust 1.96 has no alias, default or deprecation step for an associated type, shown by a compiled experiment; that the one route that keeps outside code compiling is a second trait, with `ContentReads` moved out of the governed port module; that the name is accurate and regular, so the import-direction check is the only reason to change it; and a structural rule for associated-item positions as the alternative to a rename or an allowlist. Whether a break of an unsealed public trait is acceptable at version `0.0.0`, and whether the two-trait shape is, stay open for decision. Documentation only; no product, format or API changes (#268).

- Re-export `SegmentDigest` and `RetentionViewCoordinates` at the crate root from the modules that define them, `segment_digest` and `retention`, instead of through `adapters`. Both are core-owned, and a law that reads "re-exported from `adapters` at the crate root" as "adapter-owned" reported the core modules that use them. Inside the crate, `adapters` now imports both for its own use only, so the compiler refuses the old route. `keep::SegmentDigest` and `keep::RetentionViewCoordinates` are the only public paths to the two types and name the same types as before; the new laws in `tests/crate_root_core_reexports.rs` hold the route and compare each root name with the type the public API reports. No definition moves, and no format, identity, behavior or public API changes (#280).

- Pin the count of architectural exceptions at zero and bind each exception to a decision record. `cargo xtask source-structure-check` now holds the exception register (`xtask/src/source_structure/exception_register.rs`, empty) to `EXCEPTION_CEILING`, a hand-written `0`: a register with more entries than the ceiling is refused, and so is a ceiling left above a register that shrank. An entry is a record with five required fields: a scope of one `.rs` file and one identifier, an owner, a rationale, a retirement issue written `owner/repo#N`, and a decision record written `docs/adr/NNNN-slug.md`. The cited record must exist, and one line of it must name the entry's file path and item name, each in backticks, so adding an entry, changing its scope or swapping one entry for another under an unchanged ceiling needs an edit to a decision record unless such a line is already there. A blank rationale, a directory or pattern scope, `*` or a list as the name, a bare `#N`, and a missing, misplaced or unrelated decision record are each refused with a typed error that names the file to edit; an entry that omits a field does not compile. The check reads every numbered decision record and fails closed on one that is not a regular file or not UTF-8 text of at most 1 MiB. The import-direction law accepts only a register the ratchet has admitted, and still refuses an unlisted import and a stale entry; its stale-entry diagnostic now also states the retirement issue, the cited record and the rationale. The hand-written set of the 13 landing pairs is removed: it would have let the two `src/store/reference_port_tests.rs` pairs be listed again without changing. The laws check that a numbered record exists and names the scope on one line, not that the line is a permission, that a person accepted the record or that the retirement issue is open; those stay review obligations. Tooling and documentation only; the resolver's detection, the product crates, formats and public API are unchanged (#285).

- Freeze the segment-header mutation ledger. `conformance/segment-store/v1/mutations.tsv` (schema `keep.segment-store-mutations/v1`) names 23 mutations of the segment header's fields over `empty-segment.hex` and `one-zero-segment.hex`: magic, version, flags, each fixed length, each protocol bound above and below, both algorithms, and the first and last byte of each reserved span. Each row carries its exact refusal with expected and observed values. `tests/segment_store_mutations.rs` applies every row through `AdmittedSegment::decode` and fails with the row's `case` when a mutation is admitted or refused differently, or when a row is not executed; its parser refuses a duplicate `case`, an unsorted row, an unknown operation, a noncanonical integer and a span outside the header with typed errors. The 12 hand-written mutations in `tests/segment_header/mutation_laws.rs` are now rows of the ledger, which that law reads, and it applies every header row to `SegmentHeader::decode`. The segment header has no checksum of its own; the seal binds it, and the decoder admits the header before the seal, so each row's refusal is the same with the seal kept or recomputed. The `stage` column uses the four values of the archived #107 ledger until #359 decides the refusal stage vocabulary. `KEEP-VERIFY-008` is added as Planned. Tests and corpus only: no format, decoder or API changes (#349).

- Decide how the import direction is enforced ([ADR-0012](docs/adr/0012-compiler-enforced-import-direction.md), #251): a name-set law is the interim mechanism and compiler-enforced crate boundaries are the destination. The existing resolver is frozen and stays operational until its replacement passes an acceptance gate of adversarial fixtures and fuzzing; trusted constructors stay inaccessible to untrusted callers under any crate split. No code changes here.

- Decide that the reference store is an adapter, not core ([ADR-0011](docs/adr/0011-reference-store-is-an-adapter.md), #255). The canonical layout identity preimage and its derivation are domain law, implemented once in a shared pure format layer beneath the core, and storage-specific encoding stays in adapters. No code changes here. Three of the changes that follow from the decision have landed: the import-direction law stopped governing `src/reference` and its exception list went from 13 entries to none (#281), the pipeline laws that need a store left the governed `src/pipeline` (#279), and the module moved to `src/adapters/reference` (#289). Building the shared format layer is pending (#286, #287).

- Move the reference store from `src/reference` to `src/adapters/reference`, so "adapter" has one meaning in the tree and in the import-direction law: an item under `src/adapters`. The 19 files are renamed with no content change; `src/adapters/mod.rs` declares the module, `src/adapters/exports.rs` re-exports its eight public names (`IngestionAllocation`, `IngestionError`, `PublishError`, `PublishedBlob`, `ReferenceStagedContent`, `ReferenceStore`, `ReferenceStoreCapacity`, `StagedBlob`) and the crate root takes them from `adapters`. Every public path resolves to the same item: rustdoc lists the same 437 items before and after. No behaviour, format, identity derivation or visibility changes, and no visibility widens. `cargo xtask source-structure-check` now refuses a governed module (`src/store`, `src/pipeline`, `src/authenticated_read`) that names a reference-store item, which it could not see before; the exception list stays empty, and two fixture laws in `xtask` record the refusal and the earlier shape it replaces. Two contract tests that read the moved sources with `include_str!` follow the new paths (#289).

- Move the pipeline laws that need a store out of the governed `src/pipeline` module. `src/pipeline/tests.rs` named `ReferenceStore`, `PublishedBlob` and `ReferenceStoreCapacity`, which a governed module may not do once the reference store sits under `src/adapters` (#289). Its seven laws that stage, commit and read through a store now live in `src/reference/pipeline_law_tests.rs` and reach the pipeline only through the crate root's public paths; the allocation law still measures the production `copy_layout` between two real stores. The eighth, `a_write_sink_applies_segments_exactly_once_in_order`, needs no store and builds segments with the pipeline-private `TransferSegment::new`, so it stays in the pipeline as `src/pipeline/sink/order_tests.rs` and that constructor stays private. Every law keeps its name and its assertions; no file under `src/pipeline` names a reference-store item, and the exception list stays empty.

- Add the architecture zoo, `conformance/architecture-zoo/v1`: 104 small source trees that each try to break the import-direction law in one way, with a manifest (`keep.architecture-zoo/v1`) that states by hand whether each is a violation, lawful or unclassifiable, and records what each enforcement mechanism does with it. The record for the existing resolver is filled in and held to the live resolver by `cargo test -p xtask`: 46 violations detected, 27 trees refused, 17 violations passed in silence, 9 lawful fixtures admitted and 5 lawful fixtures falsely reported. Of the 17 silent passes, 13 show blind spots that were already documented and four were found while writing the corpus: a newly declared top-level module, file-backed or inline, a macro that assembles a path from fragments, and a projection through a core type; the corpus README lists all 17. The corpus covers the ten categories the ruling on #251 requires and carries the resolver's existing negative tests, which stay in place. The name-set and crate-boundary columns are `not-yet-run` (#288). The resolver, the checked source and every product crate are unchanged; the fixtures are data that no workspace member compiles (#284).

- Hold each store adapter to the frozen layout identities. The new laws in `tests/adapter_layout_identity.rs` regenerate the source of each of the four cases in `conformance/layout/v1/layouts.tsv` and require the `ReferenceStore`, through the `ContentStaging` port, to stage and commit it under the frozen `LayoutId`, and a `DurableSnapshot` to serve that frozen `LayoutId` with the exact source bytes and to refuse it with one digit changed as `LayoutMissing`, on Linux and macOS. The durable half is a read law: the store is populated through the production writers from a layout record that the shared codec encoded, so it binds the reader and not a durable staging derivation, which stays with #82. A further law fails when `layouts.tsv` gains a case these laws do not name. The corpus is the oracle; neither adapter is compared with the other. A published adapter suite stays with #272. Tests and one README paragraph only: no vector, identity, format, API or product behavior changes (#276).

- Map where canonical layout identity is derived. The new [layout identity derivation map](docs/architecture/layout-identity-derivation.md) records, at commit `3a9e1b87`, the one production implementation (`calculate_layout_id`, with two callers), the three constructions that do not compute, the 40 calls of `AdmittedLayout::encode_record` and the 11 that encode only to obtain an identity, the independent test oracle and frozen values, the adapter-side `impl` blocks on `LayoutId`, `AdmittedLayout`, `BlobId` and `StorageProfileId`, and who uses `LayoutDecodePolicy` and `LayoutEncodeError`. It assigns each dependency of the derivation to a row of the ownership table from the ruling of 2026-12-05 and lists five it could not assign, with the question each raises. Each list carries the search command that reproduces it. Documentation only; no code moves and no placement is decided (#275).

- Stop governing the reference store as core in the import-direction law. `src/reference` is an adapter, so `cargo xtask source-structure-check` now holds only `src/store`, `src/pipeline` and `src/authenticated_read`, test modules included, to the law. The exception list goes from 13 entries to none, with no replacement and no allowlist: 11 pairs sat in `src/reference`, and the 2 in `src/store/reference_port_tests.rs` retire because that file moves to `src/reference/port_law_tests.rs`, where it runs the same generic port laws against the reference store. An unlisted adapter import in a governed module and a stale exception both still fail the check. Until `src/reference` moves under `src/adapters` (#289), the law does not see a governed module that names a reference-store item; that stays a review obligation. Tooling, one moved test file and documentation only; no product code, public API, format or command output changes (#281).

- Classify a refused `hdiutil detach` in the macOS volume-reattach law, and report it. A hosted run failed the law once with `couldn't eject "disk5" - Resource busy` and the bare `hdiutil failed`. A process holding the image's device node is sufficient to produce that message, after the volume has unmounted; a handle the law still held refuses the unmount instead, with a different message. That a device-node holder is the only cause is not shown. The harness now fails at once when the volume stays mounted, naming what `lsof` lists on it, and asks again for a refused eject by device node, at most 20 times and with no sleep, writing each refusal to standard error; a failure without the busy exit status is never waited on. Every failed `hdiutil` invocation reports its arguments and standard error. This mitigates the hosted failure and does not remove its cause: which process held the device node is not determined, and the refusal did not reproduce locally. Three new laws hold a device node or a file open and require this behaviour, and every law that attaches the occupier image refuses one already attached and releases it whatever its body returned. The [evidence page](docs/testing-evidence/filesystem-platform-adapters.md#a-busy-detach-250) also records that the law's renumbering oracle needs the volume on the lowest free device numbers, so the law is not repeatable in place. Test harness only: no store behaviour, format or API changes (#250).

- Export the refusal payloads that crossed a public API as private types, so a caller can name them in `downcast_ref`: `FilesystemMountRefusal` (a protocol directory on another device or mount), `EntrySpellingMismatch` (a macOS lookup that resolved a differently spelled entry; defined on every platform, with the expected entry name behind `expected()`), `ExactRecordRefusal` (store initialization's marker stage and `FilesystemRetentionSnapshot::retained_root`), `ChunkVerificationError` (the reader a `TransferSource::stream_layout` consumer receives) and `TransferStop` (the writer a transfer hands to a `ContentReads` implementation). The enums are `#[non_exhaustive]`. The exact-record payload is now `ExactRecordRefusal` itself instead of a private wrapper around it. Error kinds, messages, formats, operation order and recovery behavior are unchanged. `tests/refusal_payload` provokes each through its public entry point and asserts the downcast evidence; the mount and spelling laws run on macOS only. The message on platforms with no production adapter stays, because no hosted job compiles that file; the decision record `docs/adr/preserve-typed-storage-refusals.md` gives the reasons and lists the variants that have no public law (#249).

- Admit only reviewed job-level keys on the Rust quality gates and Dependency policy jobs. The tool-install contract admitted `if: false` on either job, which skips the reviewed installs and every check in that job while `cargo xtask documentation-integrity-check` stays green; a `needs` on a skipped job, or a job-level `concurrency`, `environment` or `strategy`, was admitted the same way. A covered job may now carry only `name`, `runs-on` and `steps`. A job-level `if` reports `jobs.<job>.if` with the expected `absent` and the observed value, whatever the condition says, because the contract does not evaluate expressions; any other unreviewed key reports `jobs.<job>.<key>` under "tool install job keys are exactly name, runs-on and steps". The earlier refusals of `permissions`, `continue-on-error`, `env`, `defaults` and `container` are unchanged, and a refused key with no value or an integer value now reports that instead of "a non-scalar value". The [admission record](docs/dependencies/ci-installed-tools.md) states what makes the installs run and what the contract still does not read, including the workflow-level `concurrency` group and the removal of a step. The committed workflow is unchanged and still admitted. Development tooling only (#246).

- Report an I/O failure while store initialization verifies the marker link as that failure. A failed open, metadata read or read of `FORMAT` or `FORMAT.next` beside its stage was reported as `StoreInitializationRefusal::MarkerLinkMismatch` and its cause was dropped; it is now `StoreInitializationError::Io` at `ObservePrefix` with the filesystem's error as its source. `MarkerLinkMismatch` is reported only for a demonstrated disagreement: a name, `FORMAT` or `FORMAT.next`, observed without following it not to be a regular file, such as a symbolic link or a directory, or a name opened and found to differ in inode, length or bytes. An observation the filesystem failed is the I/O failure. A symbolic link at `FORMAT.next` beside `FORMAT`, which reported `Io` with `ELOOP`, is now that refusal. Both outcomes still return before any later phase and mutate nothing; no format, public type or recovery decision changes (#248).

- Type the refusals that the filesystem adapters still built from message strings. `FilesystemOperationRefusal` gains `SyncTargetNotDirectory`, `EntryNameNotOneComponent`, `RecoveryStageTruncated` and `NamespaceEntryCountOverflow`. The new `FilesystemProfileRefusal` replaces the single platform-profile sentence on Linux and macOS and names the first unmet requirement with its evidence: `ApfsRequired`, `Ext4Required`, `ReadOnlyMount`, `RemoteMount`, `CaseFoldingDirectory`, `CoordinateUnobserved` or `RootPrefix`. With `repository-tasks`, `ObservedSegmentStage` reports a broken write contract as `SegmentStageObservationRefusal` with both byte counts. Each travels as the payload of the same `io::Error` as before, so callers recover it with `get_ref` and `downcast_ref`. Error kinds, the set of admitted directories, formats, operation order and recovery behavior are unchanged; the profile messages now name one requirement. Still open: the typed but crate-private payloads `FilesystemMountRefusal`, `EntrySpellingMismatch`, `ExactRecordError` with `ExactRecordRefusal`, and `ChunkVerificationError` as seen by a `TransferSource::stream_layout` consumer, plus the message on platforms with no production adapter (#249); and the I/O failure that `observe_linked` reports as `MarkerLinkMismatch` (#248). The decision record `docs/adr/preserve-typed-storage-refusals.md` gives each code path (#110).

- Add `cargo xtask documentation-policy-profile`, which runs each declared documentation-policy tests as its own bounded child with a per-test deadline, an owned scratch directory, a cleared environment and, on Linux, an address-space ceiling applied with safe `setrlimit` by a stage process before the test executable starts. The runner refuses when the declared set and the test executable disagree, and refuses with a typed diagnostic on a platform that cannot apply a declared ceiling, which includes macOS. CI runs it on Linux; ordinary `cargo test` still runs the same tests unprofiled. Network restriction and small-class denial of filesystem, process and thread use remain recorded gaps (#237, #238). Development tooling only: no format, API, dependency or `unsafe` change.

- Add an import-direction law to `cargo xtask source-structure-check`: `src/reference`, `src/store`, `src/pipeline` and `src/authenticated_read`, test modules included, must not name an item owned by `src/adapters`, whether by a direct path, a rename, a glob, `super::`, or a re-export through the crate root. The law resolves names from the module tree with its own lexer; macro-generated imports and `include!` are stated blind spots. It lands with 13 named exceptions for `LayoutDecodePolicy`, `LayoutEncodeError`, `RangeReadError` and `ReconstructionError`, all owned by #236; an unlisted import and a stale exception both fail the check. The content-store rationale now explains why `TransferSource` is sealed. Tooling and documentation only; no product code changes (#127).

- Record whether the `cargo-fuzz` that CI installs reaches the Rustix extended-attribute defect GHSA-jh2m-fhpj-3vr7. The [finding](docs/dependencies/cargo-fuzz-rustix-xattr-advisory.md) shows that `cargo install cargo-fuzz --version 0.13.2 --locked` compiles Rustix 1.1.4, inside the affected range `>= 1.0.0, <= 1.1.5`, from the lockfile published in the crates.io package and from a CI job log. Only `tempfile` depends on Rustix in that lockfile, and neither it, `cargo-fuzz`, nor Rustix itself calls the six affected `xattr` wrappers, so the defect is not reachable in the tool. The installed binary was not inspected. The pin is unchanged: 0.13.2 is the newest `cargo-fuzz` release, so no patched lockfile exists to move to. Documentation only (#242).

- Replace the source-text assertion behind `KEEP-CATALOG-004` with runtime scan-cost laws. Three laws run catalog admission and require the segment records decoded during one `admit` call to be exactly the supplied records, each once at its specified offset and length, across packings, supply orders, growing entry counts and partial catalogs over one fixed segment, beside the exact admitted records. A `cfg(test)`-only meter at the shared record decoder is the observation seam; no code compiled outside `cfg(test)` changes, and behavior, formats and public API are unchanged. The deleted `catalog_admission_does_not_rescan_segment_records_per_entry` passed while production scanned twice; the [evidence record](docs/testing-evidence/catalog-admission-scan-cost.md) states calibration and blind spots (#168).

- Extend the workflow contract to the tool installs of the Rust quality gates and Dependency policy jobs. `cargo xtask documentation-integrity-check` now refuses a changed `taiki-e/install-action` or checkout pin, a changed `tool` input (`b3sum@1.8.5`; `cargo-deny@0.18.9,cargo-audit@0.22.0`), any other install-action input, a second action, a runner other than `ubuntu-latest`, a job-level `permissions`, `continue-on-error`, `env`, `defaults` or `container`, an unreviewed `run` command containing `install`, and any extra field on the reviewed one. Other `run` steps of the two jobs stay unreviewed. A new admission record names the source of each CI-installed tool: `b3sum` comes from QuickInstall through `cargo-binstall`, checked by signature and not by a digest held here, and installing it from the upstream release with a pinned digest is tracked as #241. CI installs the same tools at the same versions (#210).

- Preserve the link-or-admission and removal-or-absence outcomes in recovery stage-completion directory-sync errors: `RecoveryStageCompletionError::SynchronizePool` and `SynchronizeStaging` gain an `outcome` field, so a retry that found the pool entry present or the stage absent no longer reports a link or removal it did not perform. These enums are not `#[non_exhaustive]`, so the new field breaks downstream code that constructs either variant as well as exhaustive patterns over them; patterns may bind `outcome` or use `..`. Messages for errors returned by the removal, link-or-admission and head-replacement capabilities no longer say "refused", "failed to remove" or "failed to finalize"; they report a stopped step with unconfirmed effects. Next-head finalization readiness, its storage port and its storage refusals describe the current head as observed rather than durable, including the `CurrentMismatch` and `CurrentView` messages. No bytes, formats, operation order or recovery behavior change (#213).

- Refuse duplicate record identities in a recovery segment stage that ends in an incomplete tail. `classify_recovery_segment_stage` checked the identity index only at an exact record boundary, so two identical records followed by a partial record header, a partial record payload or a partial seal classified as truncation and could be planned for discard. Every truncation after the segment header now requires the complete records before it to pass the same bounded identity check and otherwise returns `SegmentReadError::DuplicateRecordIdentity` with both indexes and offsets; tail-framing and record-decoding refusals keep precedence. A truncated stage now allocates the identity index within the caller's record limit. No format or public type changes (#173).

- Add canonical encoders and admitting decoders for the `keep.segment-store/v2` GC retirement intent and receipt, with typed reader-lock coordinate roles, independent golden fixtures, field-by-field corruption laws and a seeded `gc_format` fuzz target. No writer persists these records, namespace admission still refuses them on disk, and the format-definition digest is unchanged. Salvaged from the closed #107 branch (#21).

- Add the bounded streaming transfer pipeline: `transfer_layout`, `transfer_blob`, `transfer_range` and `transfer_layout_range` hand verified borrowed segments from any `ContentReads` view to a `TransferSink` exactly once in order under a `TransferWindow` and `CancellationSignal`, never upgrading partial output into a receipt; `copy_layout` streams one layout from a sealed `TransferSource` (`ReferenceStore`, `DurableSnapshot`) into any `ContentStaging` destination, which recomputes the complete identity. Salvaged from the closed #107 branch with the #127 inward port ownership; additive API, no format, durability, or recovery changes (#126, #127).

- Add the backend-neutral content-store port: `ContentReads` is implemented by `ReferenceStore` and the fenced `DurableSnapshot`, with fallible membership for durable views; `ContentStaging` and `StagedContent` are implemented by the non-durable reference store; and `StagingLimits` adds a `StagedByteLimit` that `ReferenceStore::stage_bounded` enforces before each read is hashed or staged, refusing with `IngestionError::ByteLimitExceeded`. Generic read laws with typed refusal oracles run against both backends. Salvaged from the closed #107 branch; no format, durability, or recovery behavior changes (#120).

- Filesystem and retention storage adapters carry typed refusals with expected and observed evidence as their `io::Error` payloads instead of text, and preserve the original namespace-open failure and predecessor-root decoder refusal as sources. Adds `FilesystemOperationRefusal`, `FilesystemEntryIdentity`, and `ReaderFenceRefusal`, and additive variants on `RetentionRecordRefusal` and `RetentionCurrentStateRefusal`; corrupt predecessor bytes now report `PredecessorRootRefused` rather than `PredecessorRootChanged`. Error kinds, formats, and recovery behavior are unchanged (see `docs/adr/preserve-typed-storage-refusals.md`). Salvaged from #133 on the closed #107 branch (#110).

- Update the development-only Markdown validation graph and exact admission policy to markdownlint-cli2 0.24.2. markdownlint 0.42.2 requires re2js 2.9.1, so the high-severity advisory GHSA-gg6h-894w-4m9c leaves the lock graph. On the 2026-12-04 audit the graph has four low-severity reports from the one retained katex advisory (#209).

- Opening a store requires a typed choice (#198): `FilesystemStoreAdmission::reopen`, `FilesystemCatalogSnapshot::load`, `FilesystemRetentionSnapshot::load`, `DurableSnapshot::open`, and `DurableStore::open` take a `StoreExpectation` with no default. `DurableStore::open` checks nothing until a snapshot is pinned. `Catalog` refuses any other published catalog, or none, with the expected and observed values, and `NoExpectation` accepts any valid store at the path. `ExpectedCatalog` is the caller's claim, not a verified digest: `new` takes the generation and digest a receipt or view reports, `from_recorded` rebuilds it in a later process from a recorded generation and 32 digest bytes, and `digest_bytes` returns the bytes to record. `ObservedCatalog` is the observed side of `StoreExpectationMismatch`. A mismatch from `FilesystemCatalogSnapshot::load` is the new `CatalogRestartError::Expectation`, which exhaustive matches on that error must admit. Keep stores no expectation for the caller. Recovery tools, verification loads, initialization, and the repository-task reopen take none, so their callers do not get this check. Limits: without an expectation, a torn copy may silently be the older state. A `Catalog` expectation misses rollbacks that leave the catalog unchanged. After a crash between a publication and the caller's record of it, the old expectation refuses, and accepting the observed catalog is the caller's own trust decision; every `retained-catalog` crash case (`KEEP-CRASH-074` to `-077`) asserts that refusal once `HEAD` names the successor. Enumerated laws show that every mix of two quiescent published states, and a half-length copy of any one file over the newer state, refuses with a typed absent-or-malformed cause or returns exact bytes. They do not cover a copy that holds a writer's in-flight stage, other truncation lengths, or a tear over the older state.

- Stop naming Cargo workspace members as Dependabot update directories. Dependabot refuses to update from inside a member and the job for the workspace root already updates member manifests, so those entries failed the scheduled run without adding coverage. The dependency policy check now reads the root workspace member list, refuses a member listed as an update directory, and still requires an entry for every standalone manifest.

- Admit macOS APFS as a production storage platform, on both default and case-sensitive volumes. Keep requires every existing protocol name byte-for-byte in a listing of its parent, so `head` never answers for `HEAD`. Adds a native macOS CI job; no format, dependency, or unsafe change. The crash matrix passes natively, but no power-loss experiment has been run on APFS.

- Update the development-only Markdown validation graph and exact admission policy to markdownlint-cli2 0.24.0. On the 2026-11-03 audit this removes the markdown-it and smol-toml reports and adds the high-severity re2js advisory GHSA-gg6h-894w-4m9c through markdownlint's exact pin. This is a currency update, not a demonstrated security gain: markdown-it was not loaded on Keep's path, re2js now is, and the admission records why its affected path appears unreachable. MD011 also reports slightly less, and #209 tracks removing re2js (#188).

- Update Rustix to 1.1.6, which fixes the high-severity GHSA-jh2m-fhpj-3vr7 extended-attribute undefined behavior with no Keep exposure found, and cap-fs-ext to 4.0.3 in both locked workspaces. Renew their dependency admission and pin the `RDONLY` mount-flag value in a law; selected features and the Rust floor are unchanged (#207, #189).

- Update the pinned taiki-e/install-action action to v2.88.0 in the Rust quality gates and Dependency policy jobs, which also moves the cargo-binstall version that installs the b3sum vector tool to 1.26.1. That binary's third-party QuickInstall source predates this bump, and #210 tracks admitting it (#206).

- Preserve removal and head-finalization outcomes in recovery stage-discard and next-head-finalization directory-sync errors, distinguishing effects from already-completed retries while retaining the original I/O cause and unconfirmed durability; exhaustive public error patterns must admit the new `outcome` field. Stage completion does not yet follow this rule (#213). Salvaged from the closed #107 landing branch.

- Add the feature and task roadmap, salvaged from the closed #107 branch with statuses reconciled to main at the snapshot it names.

- Add field-mutation laws for selected version-2 retention root, manifest, and head fields: rows mutate the frozen corpus record, reseal every digest and checksum they did not target, and assert the named refusal variant. KEEP-RETENTION-003 remains in progress (#212). Salvaged from the closed #107 branch; tests and ledger only.

- ADR-0010 commits Keep to one current storage format: direct initialization replaces version-1 initialization plus migration, complete stores become portable while live authority checks remain, opening requires an explicit expected-state choice before the first release, and after it Keep reads released sealed segments while writing only the current format, with explicit metadata upgrades and optional, resumable segment rewriting (#198).

- Keep has one storage format (#198, #125). In the order its units were built: `publish_retained_catalog_generation` refuses a candidate catalog that loses retained content, verifying every current retained closure against the candidate before any catalog mutation and revalidating the retention head before `HEAD` replacement. `FilesystemCatalogPublisher` stages one segment and publishes a catalog successor through that gate, catalog-stage recovery finalizes a staged head only after the same gate admits it, and `KEEP-CRASH-074` to `-077` cover writer process death. `FilesystemStoreAdmission::initialize` creates a store directly through a recoverable protocol with one durable commit point and a 41-case crash matrix (`KEEP-CRASH-081`–`091`); laws witness the order and the failure of the commit-point synchronization at an injected synchronizer, and that the production call reaches stable storage is by inspection, with no power-loss test. Migration and its public API, records, golden fixtures, and crash rows `KEEP-CRASH-053`–`073` are deleted, the persisted root device-and-inode binding is removed so quiescent copies and backups open, and the format-definition digest changes to `f1a0ce10…361d`. Version 1 is deleted: every store open refuses a root without the `FORMAT` marker, `KEEP-CRASH-001`–`030` run on initialized stores, `KEEP-CRASH-031`–`035` are retired, the `VersionTwo*` types take format-neutral names (`FilesystemStoreAdmission`, `FilesystemCatalogPublisher`, `StoreInitialization`, `classify_recovery_names`), and the format pages are one set under `docs/formats/store/`.

- Platform coordinates are live observations only (#198): the internal `FilesystemDirectoryCoordinate` carries a directory's device and mount for comparison within one operation, and the object coordinate and the Darwin coordinate domain, which existed for the persisted root binding, are removed. Nothing persists a coordinate.

- Not yet implemented: `KEEP-CRASH-079` and `-080`, process death in recovery's stage-completion link and in gated finalization's `HEAD` replacement, are reserved. The plan in #198 placed them before version 1's deletion. The owner accepted on 2026-11-05 that they follow it; #221 tracks them and blocks the first release together with #205.

- Update the repository-only serde_json parser to 1.0.154 in both locked workspaces and refresh its dependency admission; the resolved transitive graph, features, license and MSRV are unchanged (#186).

- Update the in-process BLAKE3 dependency to 1.8.7 in both locked workspaces, remove the unused arrayref license exception and renew its admission while retaining the external b3sum oracle and version-one identity contract (#94).

- Update the documentation job's pinned actions/setup-node action to v7.1.0 and move the repository workflow contract to the same reviewed commit (#183).

- Update cap-std and cap-primitives to 4.0.3 in both locked workspaces, preserving cap-fs-ext 4.0.2 and the existing typed filesystem and recovery contracts (#93).

- Update rustix to 1.1.5 across the library, repository tools, process-spawn boundary and fuzz lockfile, retaining the existing filesystem and process contracts (#102).

- Isolate durable locator subprocess laws from golden-store writer handoffs so their child launches cannot inherit another law's live lock descriptions (#178).

- Update the repository-only YAML parser to yaml-rust2 0.13.0 and refresh its dependency admission, retaining existing workflow and Dependabot refusal expectations (#103).

- Update the development-only Markdown validation graph and exact admission policy to markdownlint-cli2 0.23.3, addressing the js-yaml, smol-toml and markdown-it advisories while documenting the separate remaining braces advisory (#106).

- Current durable-surface documentation distinguishes delivered recovery, fenced authenticated reads and explicit verification from pending ingestion, GC, compaction and general candidate-catalog retained-closure admission (#130).

- Retention verification refuses observed file or symlink substitutions of a selected namespace directory as typed corruption, preserving the original selected root evidence (#114).

- Verification preserves typed canonical-namespace and no-follow entry-kind contradictions as corruption while leaving inconclusive observation failures operational (#114).

- Filesystem verification names the missing catalog-selected segment and preserves its digest, failing I/O phase and original cause instead of labeling the present catalog missing (#114).

- Selected-root verification preserves observed non-regular file evidence as typed corruption instead of an inconclusive no-follow-open error (#114).

- Published retention verification rejects unsupported depths before reading selected root evidence, even when that evidence is missing (#114).

- Removed ordinal comparison traits from verification depths; callers use each subject’s explicit supported-depth set (#114).

- Verification classifies typed migration-record and root-identity contradictions as corruption while preserving admission causes and keeping resource or unclassified I/O failures operational (#114).

- Shallow retention-root verification reports no longer claim unused catalog provenance; catalog coordinates are attached only after successful closure verification (#114).

- Added read-only durable verification ingress, exact moving-view conflict witnesses, selected-namespace root reports, and typed selected-root diagnostic sources (#114).

- Added complete-blob and admitted-retention-root verification reports, with catalog provenance for checked blob evidence and successful root closure, preserving exact missing members, identity/profile contradictions, resource failures, and original typed causes (#114).

- Added allocation-free verification reports for already-admitted physical segments and logical chunk/layout records, with explicit subject-specific supported depths (#114).

- Admitted catalog snapshots can report explicit framing, checksum, or catalog-reachability evidence with immutable subject coordinates; unsupported requests refuse without claiming blob completeness or retention closure (#114).

- Durable read diagnostics render their boundary once while preserving each original typed source for error-chain reporters (#109).

- Caller-supplied malformed durable layout records now preserve the reconstruction or range input-decode boundary instead of reporting committed-layout corruption (#109).

- Corrected durable-read allocation documentation: the caller's aggregate byte limit caps catalog-selected segment bytes; catalog bytes and decoded metadata have separate bounds and allocate additionally (#109).

- Clarified the root-directory synchronization and precise admission-time I/O failure performed when opening a durable reader snapshot; the existing platform policy and runtime behavior are unchanged (#109).

- Reference and durable reads now share an inward authentication core and immutable chunk port, preserving public receipts, precise errors and codec admission at the adapter boundary (#109).

- Retention and durable snapshot readers now enforce the existing version-two filesystem profile through the same opened directory capability, rejecting unsupported filesystems without acquiring writer authority (#109).

- `DurableStore::open` now fixes an absolute locator and returns a typed result, preventing later working-directory changes from retargeting a handle; locator failures preserve their original I/O source (#109).

- Selected retention-root reads now refuse a canonical root belonging to another namespace, preserving typed expected/observed namespace digests before durable snapshot admission or output (#109).

- Added an in-progress fenced durable read API with view-bound reconstruction and range receipts; full read-law and Worldline acceptance remains tracked in #109.

- Strengthened writer-lock replacement evidence with a private after-lock scheduling checkpoint, exact refusal and preserved file bytes; production lock ordering and public behavior are unchanged (#169).

- Migration compatibility laws preserve version-one bytes and reject version-one authority at every forward prefix; public version/flag refusal tests and bounded seeded recovery-planner fuzzing extend transition evidence (#112).

- Completed migration recovery now verifies the version-two namespace before reporting success, refusing unknown reserved GC/recovery entries without effects while preserving published retention state (#111). Recovery storage implementors must supply the new read-only `verify_complete` capability.

- Migration restart laws preserve complete filesystem witnesses when rejecting damaged records and pools, conflicting or substituted stages, invalid ordering, copied-root identity, changed inventory, foreign receipts, unknown names and wrong kinds (#111).

- Reader-fence process scenarios retain migration writer authority through collector preparation, removing a release/reacquire gap without changing production lock semantics (#174).

- Linux public snapshot process laws verify reader-death fence release, persistent lock identity and exclusion of new readers during collection with kernel-observed ordering (#113).

- Retention model histories now include release and restore, with expected generations and anchor sets derived independently from requested operations rather than copied from publication candidates; exact stale/retry refusals remain checked (#128).

- Public filesystem-stage integration laws now exercise production ext4 admission, exclusive creation, canonical sealed bytes, and preservation of unsealed evidence through the promised `segment_filesystem_stage` target (#147).

- Repository-task catalog publisher construction now enforces the production filesystem profile even when given an existing writer lock; catalog publication crash campaigns use ordinary platform admission (#150).

- Sealed segment receipts no longer expose writable stages through `map_stage`. Repository crash injection uses a private-stage observation wrapper whose sealed conversion preserves stage identity and publisher authority without handing storage to callbacks (#146).

- Incomplete version-one segment seals now refuse observed fixed-framing corruption before recovery assessment can authorize discard, preserving precise seal diagnostics (#171).

- Retention recovery execution errors report the exact failed boundary, original typed cause, known namespace effects and uncertain effect/durability; retries freshly observe the store. Observed stage identity remains binding across reopening, and cleanup preserves verified pool evidence rather than promising the removed pathname survives (#99).

- Retention recovery now preserves incomplete stages and requires explicit disposition before any recovery mutation or publication retry; automatic incomplete-stage disposal is deferred by maintainer decision (#99).

- Complete-stage cleanup now verifies the retained source as well as the pool target before unlink, detecting source substitution while retaining the opened evidence (#99).

- Earlier retention prefix-validation entries describe historical diagnostic fixes. They do not claim that the current landing automatically discards incomplete stages or proves every prefix has a canonical completion (#99).
- Recovery preserves interrupted initial roots, manifests and heads as corrupt evidence as soon as any available predecessor byte is nonzero, while retaining possible successor prefixes (#99).

- Recovery rejects partial anchors when even their greatest canonical completion cannot follow the preceding anchor, preserving the exact offending stage (#99).

- Recovery preserves partial layout-length fields whose minimum possible completion exceeds the format ceiling, with an explicit prefix-bound diagnostic (#99).

- Recovery preserves partial root anchors with contradictory embedded identity bytes or invalid complete layout-length fields, sharing the identity codecs' rules (#99).

- Recovery preserves partial manifest entries whose namespace prefix cannot satisfy strict ordering or whose completed root-generation field is zero (#99).

- Recovery validates complete anchors and manifest entries inside interrupted bodies, preserving malformed identities, zero generations and duplicate ordering violations before discard (#99).

- Recovery verifies available root and manifest digest and checksum bytes and complete body-set digests before discarding interrupted stages, preserving provably corrupt records (#99).

- Recovery admits each closure-limit field as bytes arrive, preserving impossible partial bounds and invalid complete fields with precise typed diagnostics (#99).

- Recovery rejects every available contradictory byte of an interrupted registered-profile identity, version or digest and preserves the root stage (#99).

- Recovery preserves interrupted roots with invalid complete realization-profile or closure-policy groups, returning the exact domain refusal before stage discard (#99).

- Recovery preserves interrupted roots and manifests whose complete generation/predecessor fields contradict initial or successor history (#99).

- Recovery preserves interrupted roots declaring empty or oversized namespaces, applying the domain length rule before payload arrival (#99).

- Recovery preserves interrupted root and manifest stages that declare counts above the format ceiling, even when their declared lengths are self-consistent (#99).

- Recovery rejects and preserves short root and manifest headers whose complete size fields contradict their declared record length (#99).

- Recovery verifies available checksum bytes in interrupted head stages and preserves contradictory prefixes as corrupt evidence instead of discarding them (#99).

- Recovery preserves short heads whose complete generation/predecessor fields contradict initial or successor history, sharing semantic admission with complete head decoding (#99).

- Recovery preserves interrupted head stages whose complete manifest-length field violates canonical bounds or alignment, returning the precise corruption cause instead of discarding them (#99).

- Clarify that retention recovery and fenced readers are implemented but still under correctness remediation and independent review; link the completed process-death reader evidence and name remaining recovery gaps (#99).

- Filesystem recovery tests now require the exact checksum-corrupt root-stage refusal and unchanged retained evidence, with calibrated diagnostic and deletion checks (#99).

- Recovery now reports `ManifestStageWithoutRootStage` when complete head and manifest stages lack their root stage, instead of incorrectly reporting a missing manifest; refusal preserves retained evidence (#99).

- The retention process-death matrix now independently reads the recovered head generation and exact selected-root bytes before forward retry, including absence before publication (#99).

- Successor recovery evidence now covers every ordered publication prefix and verifies the recovered generation and exact selected-root bytes through the fenced reader; the ledger distinguishes this from sampled mid-write truncations (#99).

- Publication now identifies recovery-observation failures through `RecoveryObservationRefused`, preserving the original typed or OS cause in its error chain; explicit recovery and later planning/execution boundaries retain their existing behavior (#99).

- Publication tests now require the exact missing-manifest recovery refusal for a retained complete head, rejecting unrelated recovery errors (#99).

- The fenced reader corruption law now requires the precise checksum-mismatch cause and expected/observed checksum bytes instead of accepting any root error (#99).

- Correct the retention recovery documentation's obsolete integration status and explicitly retain its open incomplete-stage pinning and post-removal failure findings (#99).

- Recovery fixtures now use production's head-to-manifest binding validation, preventing independently valid but contradictory records from becoming observed retention state (#99).

- Repository-task migration admission now reports root capability-clone failures as namespace failures and identity-probe failures as root-identity failures, preserving their I/O causes (#99).

- Reader collection tests now reject same-generation digest changes and require preserved I/O causes at all three read boundaries, using returned payloads instead of script load counters (#99).

- Retention model tests now require exact preparation and superseded-publication refusals, including their identifying coordinates; unrelated errors no longer satisfy a rejected transition, and the harness sequence-count assertion is removed (#99).

- Derive the recovery manifest read bound from the codec's checked framing calculation and semantic entry limit, removing a separately maintained size literal (#99).

- Keep the reader fence private to the crate; callers retain snapshots through `FilesystemRetentionSnapshot`, which owns the fence for its lifetime (#99).

- Retention readers load catalog bytes through the originally pinned store directory, so replacement of its ambient path cannot redirect catalog collection into another directory.

### Added

- Model-based retention evidence: every three-operation sequence over initial
  publications of two namespaces, successor, release, restore, byte-identical
  retry, and stale initial (343 sequences, each in a fresh migrated store) agrees with a
  deterministic namespace-to-(generation, anchor-set) map and liveness after
  every step, observed through the fenced reader view; a source contract
  keeps clocks, paths, environment, and identity out of the retention core.
- `FilesystemRetentionSnapshot` is the version-two reader view: it admits the
  root as version two, acquires a shared `ReaderFence` on `reader.lock`,
  double-collects the catalog and retention heads around loading through
  `collect_retention_view` (bounded by `ReaderAttemptLimit`, refusing an
  exhausted limit or an absent catalog), binds the catalog snapshot, the
  retention head, and its manifest, and verifies each selected root against
  the manifest on demand while the fence is held.
- Storage-independent retention recovery planning: `assess_root_stage`,
  `assess_manifest_stage`, and `assess_head_stage` classify each fixed stage
  as absent, complete, truncated, or corrupt through the decoders' own
  truncation laws; `plan_retention_recovery` turns that evidence, the observed
  current state, and pool-entry observations into an ordered
  `RetentionRecoveryPlan` (discard a pre-effect truncated stage, link and
  protect complete orphans, finalize a complete head over linked stages, clean
  up stages the published head already names) or a typed
  `RetentionRecoveryRefusal`. `RetentionRecoveryStorage` names one blocking
  capability per step and `execute_retention_recovery` runs a plan in order,
  stopping at the first refused step with the completed prefix named in
  `RetentionRecoveryError`. `FilesystemRetentionPublicationAuthority::recover`
  observes the stages within their format bounds, reopens complete stages
  bound to their identity, and executes the plan under the retained writer
  lock, so a crash after the head stage is synchronized finalizes on restart
  and a byte-identical retry is already committed. Laws drive every
  publication prefix from 0 through 18 phases, truncate each stage mid-write,
  and replay successor prefixes over a published generation; each recovers to
  its documented state, recovery is idempotent, and the forward retry reports
  the predicted outcome. Publication runs that recovery as its first step, so
  an interrupted publication no longer waits for a human unless it left a
  complete orphan; `RecoveryRefused` and `RecoveryStepRefused` carry
  recovery's own errors through `RetentionCurrentStateRefusal`. The crash
  matrix gains `KEEP-CRASH-036` through `052`: a child migrates a golden
  bundle store, publishes retention generation one, and is killed before,
  during, or after each of the seventeen phases; restart reopens the store,
  runs recovery, and requires the documented steps, outcome, and forward
  retry. `FilesystemVersionTwoAdmission::reopen_unchecked_for_repository_tasks`
  and `FilesystemStoreMigrationAuthority::open_unchecked_for_repository_tasks`
  give repository tools the same bypass version one already had.
- Recovery receipts retain the exact observed namespace prefix and bound
  migration intent digest, including observations of completed migration.

- Recovery jointly verifies retained stages and canonical records during
  adoption, refusing substituted canonical inodes before forward execution.

- Late-stage refusals report receipt effects as receipts when no marker
  artifact exists.

- Migration recovery revalidates current writer authority before observing
  residue, preventing stale expected intents from admitting a corrupt store.

- README recovery and reader-fence gaps point to their current open owners.

- Migration recovery planning, bounded filesystem residue admission, explicit
  truncated-stage discard, and receipts listing resumed phases. The production
  crash matrix now includes 68 migration process-death cases (Refs #108).

- `FilesystemRetentionPublicationAuthority` executes the 17 ordered retention
  publication phases against a completely migrated version-2 root. It stages
  `root.next`, `manifest.next`, and `head.next` exclusively, verifies device
  and inode identity at every transition, hard-links both immutable pool
  entries without replacement, atomically replaces `retention/HEAD`, and
  removes retained stages only after its canonical target verifies. A
  successor is admitted only when the prepared head names the observed
  manifest as its exact predecessor at the next liveness generation; a
  superseded candidate, an exact already-committed retry, and every retained
  stage refuse or return with zero retention mutation.
- `FilesystemVersionTwoAdmission::reopen` grants version-two writer authority
  as its own type, so no version-one publisher can consume it. It reopens
  `FORMAT`, `migration.intent`, and `migration.receipt` without following
  links, bounds each to its canonical length, admits the receipt only against
  the decoded intent and marker, and on Linux admits `retention`,
  `retention/roots`, `retention/manifests`, `gc`, `recovery`, and
  `recovery/dispositions` against the root's filesystem, mount, and inode
  flags exactly as the version-1 protocol directories are admitted.
  `FilesystemPlatformAdmissionError::MigrationRecord` names a record refusal.
- `observe_current` returns the published retention head and its
  cross-verified pool manifest.
- `RetentionCurrentStateRefusal` travels as the source of every `InvalidData`
  that filesystem current-state verification returns, so a superseded
  candidate, a stale committed retry, an absent head over populated pools, and
  each corruption or decode refusal are distinguishable to callers and
  preserve their underlying decode errors.
- Version-2 format marker, typed canonical intent and receipt construction,
  and record admission bind exact catalog, predecessor, root, definition,
  store, empty-state, checksum, digest, and synchronization-mask coordinates.
- `StoreMigrationPhase` freezes the 21 migration transitions with explicit
  storage and verification-first execution. The filesystem migration
  authority derives and revalidates one canonical intent from exact Linux
  root, namespace, head, catalog, and inventory coordinates; its streamed
  inventory is bounded and completely admits every immutable-pool artifact
  under the writer lock.
- Retention preflight combines expected-generation planning with
  deterministic closure verification, and authority-revalidated 17-phase
  orchestration returns its receipt only after durable cleanup.
- The `retention_format` and `migration_format` fuzz targets drive the
  retention root, manifest, and head decoders and all three migration record
  decoders.
- Specified `keep.segment-store/v2` retention values, root generations,
  liveness manifests, reader snapshots, one-way staged migration, exact crash
  boundaries, and reserved GC/disposition records. Validated public
  `RetentionNamespace`, namespace-digest, `RootGeneration`,
  `LivenessGeneration`, `RetentionAnchor`, realization profile, closure limits,
  and semantic root values now establish the core boundary. The canonical root
  encoder reproduces the independent version-2 golden bytes, and the decoder
  verifies framing, checksum, root digest, anchor-set digest, nested identities,
  resource bounds, canonical anchor order, and semantic invariants before
  admission. Validated global manifest values and their canonical encoder and
  decoder now reproduce the independent manifest fixture and enforce liveness
  history, namespace uniqueness, bounds, ordering, and all three integrity
  layers. Typed manifest lengths and semantic global heads now reproduce and
  admit the exact 144-byte head fixture with fixed framing, checksum-first
  semantic admission, and explicit generation-history laws. Storage-independent
  transition planning now compares absent or exact-generation expectations,
  admits only same-namespace exact successors, preserves expected and observed
  stale coordinates, and distinguishes byte-identical already-committed
  replay. Deterministic storage-independent closure verification now derives
  unique catalog members, enforces exact node, depth, encoded-byte, and
  physical-byte accounting, replays the registered storage profile,
  authenticates each complete retained blob, and emits a catalog-bound
  canonical closure digest. Version-1 immutable bytes remain authoritative;
  production version-2 writing remains unavailable until issue #19's
  executable evidence is complete.
- Accepted ADR-0009 defines caller-supplied retention namespaces,
  `BlobId`/`LayoutId` reconstruction anchors, fail-closed canonical closure,
  generation-checked retention publication, immutable liveness snapshots,
  release nonclaims, and GC evidence boundaries. This records the M4 design
  contract; it does not claim that retention transitions or GC are
  implemented.
- Checked catalog generations; canonical catalog and publication-head codecs;
  exact logical-record-to-segment admission with one bounded physical lookup
  plan, one scan per referenced segment, and refusal of every unreferenced
  caller-supplied segment during construction or admission; deterministic
  successor proofs; immutable reader snapshots; seeded parser fuzzing; and
  `BTreeMap` transition-model evidence for `keep.segment-store/v1`.
- Blocking `FilesystemCatalogPublisher` publication under a persistent
  kernel-managed writer lock and required `FilesystemPlatformAdmission`, with
  pinned directory capabilities,
  no-replacement immutable-pool links, complete post-link verification,
  explicit file and directory synchronization, transitive `head.next`
  verification, atomic `HEAD` replacement, and stale or recovery-required
  refusal before mutation. New filesystem segment publication consumes the
  sealed stage through its creating publisher, checks process-local publisher
  authority, and closes the writable handle before any immutable-pool link;
  publisher teardown closes every retained writable handle before releasing
  writer authority.
  Retry of an already-current complete candidate re-synchronizes the root and
  returns an explicit `CatalogPublicationOutcome::AlreadyPublished` receipt
  without repeating publication mutations. Retained `head.next` or
  `current.cat`, an unselected `current.seg`, and every fixed-name stage on an
  already-current retry now refuse at current-state verification before any
  publication mutation. An absent `HEAD` with any retained segment-pool or
  catalog-pool entry also refuses before mutation.
- Bounded `FilesystemCatalogSnapshot` restart loading that follows only exact
  checksummed head, catalog, and segment coordinates; refuses symbolic links,
  nonregular files, malformed or conflicting bytes, dangling entries, and
  resource-limit violations; and retains immutable bytes for pinned logical
  reads.
- Public, allocation-free `SegmentHeader` admission and emission for the exact
  `keep.segment-store/v1` 64-byte header, with field-complete typed refusals
  and golden-corpus evidence.
- Public, allocation-free `SegmentRecordHeader` admission and emission for the
  exact 112-byte chunk and flat-layout record grammar, with typed logical
  identities, checked length derivation, and field-complete corruption laws.
- Borrowed `ChecksummedSegmentRecord` and `AdmittedSegmentRecord` states for
  bounded complete-record framing, checksum verification, logical
  content-identity admission, and allocation-free chunk preparation.
- Public, allocation-free `SegmentSeal` admission and emission for the exact
  128-byte immutable-segment terminator, with checked physical coordinates,
  domain-separated digest verification, and seal-checksum corruption laws.
- Borrowed `AdmittedSegment` reading with explicit record and layout resource
  limits, exact nested framing and identity admission, physical-order record
  iteration, trailing-byte refusal, and duplicate-identity index reservation
  bounded by both the configured count and physical record-header capacity.
- Consuming `StagedSegment` transitions and immutable `SealedSegment` receipts
  for exact append-only record writing, streaming seal construction, explicit
  prefix/sealed flush-and-sync order, phase-typed I/O refusals, and a fallibly
  reserved membership index for sublinear duplicate admission.
- Writer-authorized `FilesystemSegmentStage` creation for the fixed
  `current.seg` staging name, with a lifetime that retains the
  `FilesystemCatalogPublisher` lock, atomic no-replacement admission,
  preserved existing evidence, zero-origin writing, and no implicit cleanup
  from `Drop`.
- Rust cargo-fuzz coverage for the public segment header, record header,
  complete record, seal, and complete-segment parser boundaries, seeded from
  the canonical version-1 segment fixtures through `cargo xtask`.
- ADR-0005 and the implementation-independent `keep.segment-store/v1`
  protocol: exact immutable segment, catalog-generation, and publication-head
  grammars; canonical ordering, bounds, and domain-separated checksums;
  one-writer/many-reader publication with explicit flush, synchronization,
  atomic replacement, and directory-synchronization order; stable
  `KEEP-CRASH-001`–`035` transitions; typed recovery classifications; and
  golden physical artifacts. Directory-synchronization crash classes admit
  both the lawful pre-sync and durable namespace states, and recovery admits
  only the exact verified stage/pool digest duplicate created by interrupted
  hard-link publication. Fresh-store initialization is writer-locked,
  idempotent across every partial canonical namespace set, and admitted only
  after root synchronization. Explicit recovery can complete a durable
  fixed-name stage into its immutable pool and durably clear the stage without
  promoting a publication head. Explicit discard receipts now follow
  synchronization of the stage's actual parent: `staging` for segment and
  catalog stages, or the store root for `head.next`. Segment and catalog
  production are implemented; crash recovery remains assigned to issue #17.
  The golden corpus now includes a generation-2 catalog/head pair whose
  predecessor field is the exact generation-1 catalog digest.
- A deterministic, bounded, license-safe streaming CAS benchmark corpus and
  release-only `cargo xtask benchmark-baseline` workflow covering all required
  ingestion, edit, deduplication, range-read, verification, and input
  partitioning scenarios. The versioned TSV report records exact semantic I/O,
  amplification and reuse ratios, p50/p95/p99 wall latency, process CPU time,
  throughput, allocations, incremental peak live heap, five chunking-profile
  comparisons, compiler/target/Git/host identity bound across execution,
  refusal of ambient code-generation settings and external Cargo
  configuration, single-writer recoverable artifact publication, and an
  explicit refusal to invent regression thresholds before controlled baseline
  history exists.
- Validated half-open `ByteRange` coordinates and allocation-free range
  planning, plus exact synchronous reference-store range reads that load only
  overlapping chunks, authenticate each selected complete chunk before
  slicing, reauthenticate before output, and return a receipt whose deliberately
  narrow verification scope excludes the complete blob, unrequested chunks,
  and storage-profile boundaries. Caller-supplied layouts and records must
  resolve to a committed target-layout binding before chunk lookup.
- Expected-`BlobId` staging with typed complete-stream mismatch refusal; the
  Golden File Worldline scenario and every claimed-content mutation now run
  through public stage, commit, and reconstruct APIs instead of only the
  private test model.
- Publication now calculates and validates the final materialized-byte count
  before changing visible reference-store state, so intervening capacity
  exhaustion cannot expose a partial commit.
- Publication refuses staged work whose destination lacks a required chunk,
  preventing cross-store commits from exposing incomplete layouts.
- Bounded canonical layout-record reconstruction with typed pre-output refusal
  for malformed records, zero-progress and over-reporting writers, output I/O
  failures, conflicting stored chunks, corrupted chunk content, and ordinary
  publication attempts that would silently repair missing committed chunks or
  missing, incomplete, or wrong-target committed layout indexes.
- Exact synchronous reference-store reconstruction that authenticates every
  chunk, the registered storage-profile boundaries, and the complete named
  blob before output, reverifies chunks during emission, completes short
  writes, retries interruptions, and reports missing or mismatched content
  with typed expected and observed identities.
- Capacity-bounded streaming ingestion into a non-durable in-memory reference
  adapter, with exact blob, chunk, and layout identity calculation, typed
  source and capacity refusals, streaming enforcement of the caller's layout
  entry cap, identity-based chunk deduplication, and an explicit
  staged-to-visible commit transition.
- An independent field-by-field flat-layout fixture oracle that verifies every
  fixed offset, checksum, and `LayoutId` before cross-checking the production
  encoder.
- Validated flat-layout admission with explicit entry caps and an exact
  canonical version-1 encoder backed by every frozen record and `LayoutId`
  witness.
- Bounded flat-layout decoding through explicit parse, validate, and admit
  stages with deterministic first-failure errors for every frozen structural
  mutation and optional final expected-`LayoutId` verification.
- Generated flat-layout canonicality properties and a continuous
  `layout_record` decoder fuzz target seeded through the Rust `xtask` with all
  four frozen binary records.
- Canonical `StorageProfileId` text coordinates and explicit admission of the
  frozen `fastcdc-64k-v1` profile through `RegisteredStorageProfile`.
- Canonical binary and text `LayoutId` coordinates with typed plan-length and
  digest mismatch reporting backed by every coordinate refusal vector.
- The canonical `keep.flat-chunks/v1` durable layout specification, typed
  `LayoutId` grammar, checked flat-plan bounds, domain-separated checksum,
  exact golden records, field-complete `LayoutId` refusal tables and
  cardinality-before-aggregate first-failure plan mutation ledger, and
  verified storage-profile boundary replay law.
- Canonical version-1 `ChunkId` calculation in a domain distinct from
  `BlobId`, with independent golden vectors.
- A constant-memory `FastCdc` detector for `fastcdc-64k-v1` that preserves
  boundaries and chunk identities across arbitrary feed partitioning, batches
  contiguous identity-hash updates, and enters an explicit failed state after
  a typed refusal.
- Typed `ChunkLength`, `ChunkOffset`, and `ChunkSpan` values, corpus-driven
  property and adversarial tests, measured allocation and throughput evidence,
  and a fail-closed streaming CDC fuzz target.
- Canonical version-1 `BlobId` calculation over exact logical bytes using a
  one-pass, length-committing BLAKE3-256 preimage.
- Strict, allocation-bounded text and fixed-width binary `BlobId` codecs with
  typed refusal for malformed and unsupported encodings.
- The implementation-independent Golden File Worldline v1 conformance corpus,
  independent vector checker, mutation cases, and bounded reference model.
- A versioned Gear64/FastCDC content-defined chunking profile, canonical
  `StorageProfileId`, and language-neutral golden boundary corpus.
- Initial repository foundation.

### Changed

- Documentation refreshed after the version-two merge: the README, the
  version-two overview status, the closure and recovery status lines, the
  reconstruction contract's retention note, and the requirements ledger state
  what is implemented and what remains planned in #19, #21, and #97.
- The version-two retention and recovery pages each split their largest
  sections into `retention-publication.md` (closure admission and the
  generation transition) and `migration-recovery.md` (the one-way migration
  protocol and partial-migration recovery), so every page sits well under the
  300-line review threshold; the overview routes to both and the protocol
  contract pins their phrases.
- The README's two overlong link lines use reference-style links so every
  line fits the 80-column width without breaking a URL.
- Retention pool and namespace name predicates live beside their emitters in
  one module, and the namespace census classifies entries from the directory
  listing's file type instead of a metadata call per entry; its doc states the
  bound on the work it performs.
- The version-two admission type boundary is proven by a `compile_fail`
  doctest on `FilesystemRetentionPublicationAuthority::open`; the source
  contract keeps only per-file markers instead of exact signatures.
- Version-1 and version-2 pool and namespace filenames render their digest
  component through one shared lowercase-hexadecimal renderer instead of two
  identical private copies.
- Stage publishers and fixed-record readers share one exact-record module for
  no-follow non-blocking opens, exact-length reads, trailing-byte refusal,
  device-and-inode reverification, absence checks, and no-replacement links;
  the retention stage, the migration fixed-record stage, the retention
  current-state reader, the version-two record reader, and the version-one
  segment and catalog publishers' pool links consume it, the three pinned
  directory identity types collapse onto its `EntryIdentity`, and a contract
  test keeps ported modules from reimplementing those primitives.
- The retention FIFO laws run only on Linux through `mknodat`; the `mkfifo(1)`
  fallback for other hosts is removed, and a contract test keeps every module
  under `src/` free of process spawns. The fallback's spawned child briefly
  held copies of other tests' lock descriptors, which surfaced locally as an
  intermittent `WriterLock { source: Busy }` at reopen.
- The formats index and the version-two overview state what is implemented
  (one-way migration, version-two reopen, forward retention publication) and
  what remains planned in issue #19 (retention recovery, reader fencing,
  collection), instead of describing the whole version as planned.
- `FilesystemPlatformAdmissionError` is `#[non_exhaustive]`, so a future
  admission refusal can be added without a breaking change; a source contract
  pins the attribute.
- `ObservedRetentionState` carries the decoded head and manifest alongside
  their exact bytes, so disposition, already-committed verification, and
  predecessor verification decode each record once; the disposition names the
  observed state it was derived from, which removes an unreachable
  already-committed-without-a-head refusal.
- The retention head, catalog head, format marker, migration intent, and
  migration receipt readers take their fixed record lengths from the decoders
  that define those formats instead of restating the numbers; a contract test
  keeps the record-reading modules free of bare length literals.
- Version-one reopen refuses a migrated root, and `admit_version_two` owns the
  separate version-2 namespace boundary. Version-one recovery adapters refuse
  version-two residue at the store root before pinning any pool: a format
  marker, reader fence, migration record or stage, or a `retention`, `gc`, or
  `recovery` directory means recovery discard, completion, resume, and
  finalization refuse instead of rewriting a migrated store's version-one
  pools. Unknown entries continue to be refused by recovery name
  classification.
- The Rust quality gates now build the crate documentation with
  `cargo doc --workspace --no-deps --locked`, so a broken intra-doc link under
  `#![deny(warnings)]` fails CI instead of only failing anyone who documents
  the crate locally.
- The adapters module root now declares modules only: its public re-export
  surface lives in `adapters/exports.rs` and the recovery-stage adapters live
  under `adapters/recovery/` behind one facade. No public path changed; the
  root fell from 498 lines to 238 against the 500-line hard ceiling.
- Restart artifact reads use one exact read into a pre-reserved buffer followed
  by trailing-byte rejection; the interim chunked transfer layer, which pumped
  every artifact through an 8 KiB buffer without lowering peak memory, is
  removed with no change to refusal behaviour.
- Repository crash-matrix execution now terminates isolated writer process
  groups at all 105 canonical before/during/after coordinates, retains open
  writer and stage authority until termination, executes production
  initialization, segment-writing, catalog-publication, and recovery-discard
  protocols through fault-injecting port decorators, and verifies exact Golden
  File Worldline namespaces, bytes, hard links, released locks, recovery
  classifications, immutable artifacts, and published visible state after
  restart. CI runs the complete matrix in debug and optimized profiles.
- Production filesystem initialization now admits only one documented
  writable, non-casefolded Linux ext4 profile, independently applies it to
  every existing protocol directory, requires each child to share the root's
  device and mount identity, refuses ambiguous or foreign root namespaces
  before mutation, completes the canonical directory shape idempotently,
  retains writer authority, and returns only after synchronizing the root.
- Published filesystem stores can now reacquire writer authority without
  mutation through a typed platform-admission boundary that requires the exact
  initialized root shape plus a regular `HEAD`.
- Writer-lock acquisition now reopens `writer.lock` after kernel locking and
  refuses when the resolved entry no longer has the locked device and inode.
- Writer authority now also retains an advisory lock on the pinned store-root
  inode, so replacing `writer.lock` cannot split live cooperative authority.
- Recovery inventory now counts the root and three protocol directories before
  retaining names, enforces the configurable protocol-bounded entry ceiling,
  stops namespace counting at the first globally excessive entry, refuses
  count drift and duplicates exactly, and returns deterministic
  namespace-and-raw-byte ordering through a read-only storage port.
- Filesystem recovery inventory now pins the root and all three protocol
  directories without following links, verifies child-directory identity
  before and after bounded scanning, and preserves raw Linux entry-name bytes
  without mutating protocol state.
- Fixed recovery stages can now be fingerprinted relative to the pinned
  recovery inventory capability. Observation admits only regular files, never
  follows links, streams under the name-selected bound, and refuses entry
  replacement or length drift without mutating protocol state.
- Complete caller-supplied segment-stage bytes now classify as a validated
  reusable prefix, a complete admitted immutable segment, or an exact
  truncation only while every available fixed-framing byte remains canonical.
  Proven partial-framing corruption, complete-looking corruption, duplicate
  identities, and caller-policy excess remain typed refusals.
- Storage-independent reusable-segment recovery now plans only from an exact
  reusable assessment within the selected resource policy, consumes reopening
  authority, re-admits the materialized prefix against saved evidence, rebuilds
  digest and duplicate-identity state, and returns the ordinary append-only
  stage without rewriting admitted bytes.
- Filesystem reusable-segment recovery now retains pinned root, namespace, and
  writer-lock authority in the returned stage; reopens `current.seg` read-write
  without following links or truncation; bounds, materializes, and re-admits
  its exact prefix; recomputes exact stage evidence immediately before handoff;
  revalidates the final entry and append position; and refuses missing,
  changed, linked, replaced, or namespace-drifted evidence before writing.
- Complete caller-supplied catalog and candidate-head stages now distinguish
  exact fixed-header, declared-body, or fixed-width truncation from canonical
  bytes only while every available fixed-framing byte remains canonical.
  Proven partial-framing corruption, complete-looking corruption, and
  oversized stages remain typed refusals without claiming transitive catalog
  reachability.
- Read-only recovery assessment now admits materialized stage bytes only when
  their canonical-name stage, exact length, and recomputed versioned
  fingerprint equal prior observation evidence, then dispatches through the
  stage-selected semantic classifier.
- Explicit truncated-stage recovery now plans only from an exact semantic
  truncation, retains its evidence and reason, refuses changed evidence before
  mutation, and returns a discard receipt only after the name-selected parent
  directory is synchronized. An already absent stage remains an idempotent
  input and still requires synchronization.
- Filesystem truncated-stage discard now admits the platform, retains the root
  and `writer.lock` locks, pins every protocol namespace, reopens stage bytes
  without following links, refuses replacement or fingerprint drift before
  unlink, and synchronizes the typed `staging` or root parent before returning
  a receipt.
- Explicit complete-stage recovery now plans only from exact complete segment
  or catalog assessments, owns bounded stage evidence and immutable-pool
  coordinates, re-synchronizes an exact present stage before linking, verifies
  existing pool entries, synchronizes the selected pool before exact stage
  removal, and returns a valid-orphan receipt only after staging
  synchronization. It never creates or finalizes a publication head.
- Filesystem complete-stage recovery now retains pinned root and writer
  authority, revalidates exact stage evidence at synchronization and link
  boundaries, uses no-clobber immutable-pool links, never follows stage or pool
  links, preserves conflicting or replaced entries, verifies exact pool bytes,
  and accepts stage/pool, reappeared-stage, and completed pool-only retries.
- Storage-independent next-head recovery now binds a complete `head.next`
  assessment to its exact transitive catalog snapshot, admits only generation
  one over an uninitialized root or the exact successor of an expected current
  snapshot, synchronizes a ready candidate before replacement, distinguishes
  ready from already-finalized retries, and returns a receipt only after root
  synchronization.
- Filesystem next-head recovery now retains pinned root and writer authority,
  reconstructs complete current and candidate views under exact namespace and
  stage evidence, synchronizes and reverifies the candidate before atomic
  replacement, refuses reappeared candidates on retry, and returns only after
  root synchronization.
- Store initialization now exposes one storage-port state machine that admits
  the platform before mutation, opens and locks `writer.lock`, admits the three
  protocol directories in order, synchronizes the root, and preserves the
  exact failed phase without executing later transitions.
- Repository crash-matrix tooling now exposes one typed, ordered vocabulary for
  `KEEP-CRASH-001` through `KEEP-CRASH-035`. Each identifier is bound to its
  segment, catalog, head, recovery-discard, or initialization sequence, and
  only record append admits an occurrence counter.
- Catalog decoding now verifies the catalog checksum and physical digest before
  interpreting entry semantics. Corrupt identity-bearing bytes therefore fail
  at the integrity boundary instead of producing a semantic entry error.
- Filesystem catalog publisher construction consumes an unforgeable
  `FilesystemPlatformAdmission`; acquiring `FilesystemWriterLock` alone does
  not authorize production construction.
- Filesystem segment selection now consumes sealed stages through the publisher
  that created them. Process-local publisher authority prevents an unrelated
  metadata-equivalent `ClosedSegment` from authorizing retained
  `staging/current.seg` bytes.
- First catalog publication now admits an absent `HEAD` only after proving that
  both immutable pools are empty. Retained segment or catalog bytes require
  explicit recovery and remain untouched.
- Filesystem catalog publishers now retain no-follow, read-capable directory
  handles so required durability synchronization works on Linux instead of
  failing on `O_PATH` descriptors.
- The fuzz-workspace dependency gate now loads the reviewed repository
  `deny.toml` explicitly and admits non-Apache licenses only through exact
  package/version exceptions.
- Documentation corpus selection, pinned tool admission, Markdown and fragment
  checks, workflow linting, Dependabot coverage, and Node lock-graph policy now
  run through bounded Rust `xtask` code; CI and `cargo xtask verify` use that
  boundary, and the seven superseded Python checkers have been removed. The
  boundary rejects duplicate repository JSON fields and unlocked installer
  substitutions, admits only the exact reviewed Node lock artifact, retains
  simultaneous Markdown and link failures, retains both the primary tool
  failure and a simultaneous snapshot-cleanup failure, parses documentation
  workflow commands as YAML, rejects guarded or non-string `run` values,
  preserves declarations after Dependabot directory lists, refuses duplicate
  Dependabot YAML mapping keys before semantic admission, compares Dependabot
  maintenance fields as typed YAML values, requires every reviewed
  documentation CI command and the pinned Node setup action exactly once,
  admits only the exact pinned checkout and Node setup actions, requires actions
  and commands to execute in one reviewed order, rejects checkout overrides and
  unreviewed action steps, refuses
  alternate setup-node actions, requires the reviewed Node version, rejects
  unreviewed workflow/job run defaults and step execution fields, pins the
  documentation runner and job deadline, requires the exact top-level
  `contents: read` permission mapping, rejects guarded or failure-tolerant
  documentation jobs and required steps, refuses step mappings that define
  neither a reviewed action nor a run command, requires each Dependabot update
  block to choose exactly one directory field form, and requires the
  documentation workflow to run for pushes to `main` and every pull request,
  executes malformed Markdown and workflow evidence through the named
  `cargo xtask documentation-refusal-check` boundary instead of a
  zero-match-successful libtest substring filter,
  bounds each admitted documentation source to 4 MiB and each selected corpus
  to 64 MiB before external tools start, retains every selected source
  identity, refuses device, inode, size, modification-time, or change-time
  drift before and after each external tool, re-inventories complete corpus
  membership so newly added sources cannot bypass those tools, revalidates
  retained source identities after each rebuilt membership set so same-path
  replacement cannot cross the inventory boundary, executes the tools against
  a private snapshot copied from the admitted source descriptors so transient
  path substitution cannot redirect their reads, copies bounded regular
  non-Markdown namespace files exactly so link-fragment checks observe admitted
  target bytes, refuses nonregular namespace targets instead of substituting
  placeholders, retains each fixed policy file identity through semantic
  admission and external tool execution so a replaced path cannot validate
  bytes from a superseded file,
  and applies a two-minute deadline across Git inventory, validation-tool
  execution, and output collection. Validation tools clear the inherited
  environment and admit only the executable search path and `C` locale, so
  preload hooks and host-specific configuration cannot alter evidence.
  Git inventory uses a separate explicit profile that also nulls system and
  global configuration and disables optional locking, so repository overrides
  cannot redirect selection or cause incidental index writes. Failed Git
  inventory commands report their exit status and diagnostic before attempting
  path-stream decoding, so malformed stdout cannot mask the authoritative
  failure.
  Git-backed process fixtures clear the inherited environment, explicitly
  admit the executable search path and `C` locale, ignore system and global Git
  configuration, and preserve non-UTF-8 template paths without lossy
  conversion. Repository-backed Git fixtures share one bounded process
  authority with dedicated groups, null standard streams, and a two-minute
  deadline. Documentation Git inventory and tools start from one retained
  repository directory handle, so transient replacement of the ambient
  repository path cannot redirect validation. Retained and per-spawn directory
  descriptors are allocated at descriptor 3 or above, so child standard-stream
  setup cannot overwrite the working-directory authority.
  Source-structure inspection refuses nonregular executable candidates instead
  of silently omitting them from the Python and hard-line-limit policy.
  Terminal signals now become typed refusals while an external repository task
  is active, so captured and inherited child groups are killed and reaped
  before `xtask` returns. Captured-output readers finish while the process-group
  leader remains waitable, and no cleanup path can address its numeric group
  identity after the child has been reaped. Descendant cleanup evidence now
  uses a pre-established socket disconnect instead of elapsed-time reachability
  polling.
- Fuzz build and run plans now carry external process deadlines from the
  reviewed campaign policy. Both smoke and scheduled CI campaigns build every
  target under the separate build deadline before applying per-target run
  deadlines. Workflow contract evidence parses only executable `run` scalars in
  the reviewed fuzz jobs, so comments, names, and environment values cannot
  impersonate required build or run commands. Run deadlines use checked
  addition of the exploration budget and process-grace interval before
  process-group execution.
- The fuzz dependency-policy gate now grants exact MIT license exceptions to
  the reviewed `memchr` 2.8.3 and `zmij` 1.0.23 transitive dependencies while
  retaining Apache-2.0 as the default license allowlist.
- ChunkId v1 and CDC profile v1 conformance now run through one bounded Rust
  `cargo xtask conformance-check` command, including the external `b3sum`
  witness, reproducible Gear-table recipe, scalar and streaming FastCDC laws,
  source mutations, and exact boundary corpus; the three superseded Python
  programs have been removed.
- Golden File Worldline and protocol-conformance `b3sum` witnesses now share
  one external-digest process boundary. Its deadline begins before process
  spawn and stdin transfer, stdin is streamed without a combined preimage
  allocation, stdout and stderr have independent limits, and every timeout or
  collection failure kills and reaps the process group while retaining typed
  failure context. Child reaping and stalled-reader retirement use fixed
  per-step cleanup grace periods instead of blocking without limit.
- Fuzz policy admission, target reconciliation, bounded campaign execution,
  minimization deadlines, retained-corpus admission, and workflow contract
  tests now run through the repository's Rust `xtask`; the superseded Python
  fuzz scripts have been removed.
- Reconstruction output-accounting errors now expose typed `BlobLength`
  coordinates consistently.
- Public streaming CAS behavior is now checked after every operation in all
  216 exhaustive three-step sequences over admission, reads, dropped staging,
  empty blobs, idempotence, and claimed-content mismatch.
- Flat-layout decoding now validates cardinality before entry materialization
  and admits decoded coordinates through the domain's ordered one-pass
  validator, so a later zero length cannot hide an earlier entry failure.
- Golden File Worldline verification now runs through a dependency-isolated
  Rust `xtask`, cross-checks every identity-bearing digest against external
  `b3sum`, and CI refuses Rust, Python, or shell source modules that exceed the
  documented 500-physical-line hard maximum, including test modules and
  executable sources regardless of filename suffix.
- Repository source verification now uses capability-relative, no-follow file
  opens, normalizes symlink refusal at that capability boundary across Unix
  error conventions, starts Git inventory through a descriptor duplicated from
  that same admitted root, and verifies repository-root identity before
  inventory, after inventory, and after source scanning. Persistent or
  transient ambient-root substitution therefore cannot split path selection
  from source reads, and a source path replaced with a symlink is refused. The
  pure Rust boundary also refuses
  `.py`, `.pyw`, dot-only Python basenames, and Python shebangs in every
  executable regular file regardless of filename suffix, including raw
  non-UTF-8 Git paths and attached `env -S` interpreter strings. Environment
  shebangs parse exact and unambiguous abbreviated long options, combined
  short-option clusters, assignments, quoting, and split strings before
  classifying only the selected utility, so later command arguments cannot
  impersonate Python and unresolved utility substitutions fail closed. Tracked
  file modes are admitted from the Git index and must agree with the worktree,
  so a staged executable cannot defer Python screening until the next checkout.
  Source execution, shebang, and physical-line evidence now come from one
  admitted file descriptor whose identity is revalidated after each read phase,
  so path replacement or in-place mutation cannot splice different file states
  into one verification result.
- Git path inventory failures now remain primary when child cleanup, waiting,
  or diagnostic collection also fails; the secondary failure remains typed and
  inspectable. Empty path records and unterminated path bytes produce distinct,
  accurate typed diagnostics.
- The repository `cargo xtask` alias and Rust command contract are now
  explicitly silent on success and emit one typed `Error:` diagnostic with
  exit status 1 on refusal; untrusted control characters are escaped so the
  diagnostic remains one physical line.
- Golden protocol framing, field, hexadecimal, path, mutation-operation, and
  fixed-width value decoders now share a bounded fuzz surface backed by
  precise table-driven malformed-corpus refusals.
- Duplicate-refusing repository JSON admission now has a one-mebibyte fuzz
  boundary with deterministic evidence for valid nested input, malformed JSON,
  excessive nesting, and duplicate members at nested object depth.
- Deterministic fuzz seed materialization now uses a capability-bound Rust
  `xtask`, syncs and atomically publishes derived seed files without mutating
  hard-link targets, recovers interrupted fixed-name staging files, cleans
  failed stages, and gives `golden_protocol` seeds that reach every table and
  semantic parser.
- Golden File Worldline source paths now have a named version-1 lexical
  profile with typed lexical refusal reasons and an explicit portability
  rationale, and both tables and named sources refuse final-component
  symlinks.
- Filesystem-backed `xtask` tests now use collision-resistant scoped
  directories with explicit cleanup instead of PID-only paths.
- Scheduled and manually dispatched fuzz campaigns now exercise every
  registered target under centralized bounded policy, retain failures, and
  preserve minimized evolving corpora as non-authoritative test state.
- CI now runs every registered fuzz target with pinned `cargo-fuzz` and
  nightly versions, deterministic deep-state seeds, bounded per-target
  resources, and retained failure artifacts.
- Moved the canonical text and binary `BlobId` codecs out of the `blob`
  identity module into a new `adapters` boundary layer, per
  [ADR-0004](docs/adr/0004-hexagonal-boundary-architecture.md). `blob` now
  owns only identity calculation; encoding and decoding live at the
  boundary. No public API or format change.
- `BlobId`'s `Debug` output changed from `BlobId(<canonical text>)` to
  `BlobId { logical_length: ..., digest: [..] }` so core's `Debug` impl no
  longer depends on the adapter-owned `Display` impl. `Debug` output carries
  no stability contract; this is not a format change.

### Fixed

- Report the same diagnostic for a durability crash child that closes its readiness connection and then exits, whichever event the parent observes first (#466). The readiness read treated a blocked read after the child's exit as final and reported `the child exited without signalling readiness`, but the exit does not prove the child's end of the connection is closed: on Linux a concurrent spawn's child holds an inherited copy until its `exec`, so the end-of-file could arrive later, and `a_child_closing_its_connection_then_exiting_reports_the_read_error_exit_code_and_stderr` failed intermittently in release CI. `xtask/src/durability_crash_matrix/readiness.rs` now polls the child only before an accept; once a connection is accepted, it waits for the readiness byte or the end-of-file until the existing ten-second deadline, so the error is always `cannot read crash-child readiness: failed to fill whole buffer`, still carrying the exit code and standard error. A process that keeps the connection open after the child exits now ends the wait at the deadline. Three laws in `readiness/tests.rs` hold the connection themselves and force each order, including a copy closed after the exit, without sleeps. Test harness only; no product, format or API change.

- Retention recovery capabilities and execution errors preserve typed exact-record refusals and original I/O causes through `RetentionStorageError`. Callers can inspect `RetentionRecoveryError::storage_error()` directly; shared forward-stage adapters retain the typed source when adapting to their existing I/O boundary (#99).

- Reader-fence tests now replace the lock inode during acquisition, distinguish that case from nonempty lock bytes, and require the exact kernel contention errno; isolated mutations verify that the identity and exclusion assertions detect removed protections (#99).

- Reader double collection preserves catalog length and the complete retention head, so changes to validated length or predecessor coordinates cannot be collapsed into an unchanged generation/digest pair. The public `RetentionViewCoordinates` catalog tuple now includes `CatalogLength`, and its retention field carries `RetentionHead` (#99).

- Fenced retention readers preserve selected catalog and segment admission failures as `FilesystemRetentionSnapshotError::Catalog` with their exact restart source, while coordinate failures remain `View` errors; a moving head retries the speculative catalog result (#99).

- Fenced retention readers compare the opened root's restart-stable device and inode with the jointly admitted migration records before acquiring a fence or loading a catalog. A foreign binding refuses at reader admission with the exact typed identity coordinate, expected value, and observed value (#99).

- Retention recovery reauthenticates the current catalog and selected segments and replays staged-root closure laws before publication effects. Forward publication shares live verification after pure preflight and preserves prepared catalog binding. Recovery exposes an explicit catalog loading policy; the default aggregate retained-segment cap is one protocol-maximum segment (1 GiB), with larger selections refusing before mutation (#99).

- Retention recovery refuses truncated manifest or head stages whose earlier complete stage or immutable pool link is missing, preserving impossible-prefix evidence instead of deleting it (#99).

- Retention recovery requires an uncommitted head's staged root to satisfy the same generation and predecessor rules as root-only and manifest-only recovery. Already committed cleanup remains admissible (#99).

- Retention recovery reopens and authenticates the manifest-selected predecessor before publication effects, refusing missing, corrupt, or substituted roots while preserving retained evidence.

- Retention recovery refuses successor manifests that add, drop, or alter namespace entries unrelated to the staged root before linking the manifest or finalizing the head.

- Retention recovery binds a complete staged head to its manifest's exact byte length and predecessor before committing or cleaning up. Canonical but inconsistent heads refuse with existing typed planning errors and preserve published and retained evidence (#99).

- Retention recovery refuses byte-identical root or manifest pool substitutions before committing the head or removing stages. Pool observation binds exact bytes to the retained stage's device and inode and preserves the typed pool refusal (#99).

- Retention recovery admits namespace names and pool kinds before stage observation or mutation. Direct and publication-triggered recovery preserve retained evidence when unknown entries or noncanonical pool names refuse (#99).

- Recovery synchronizes the exact complete retention stage before creating its immutable root or manifest pool link or replacing the retention head. A synchronization error refuses before that publication; the retained on-disk stage remains recovery evidence.

- Interrupted retention stages with complete zero root or liveness generations now refuse recovery with the existing typed generation error before any mutation (#99). Incomplete generation fields remain eligible for canonical-prefix recovery; complete-record decoding and durable encodings are unchanged.

- Retention recovery refuses an interrupted root, manifest, or head stage when any available magic, version, fixed width, flag, or reserved byte contradicts the canonical format (#99). The typed `PrefixByteMismatch` names the actual byte and offset without inventing missing bytes; refusal preserves retained evidence. Canonical interrupted prefixes remain recoverable. Complete-record decoding and on-disk bytes are unchanged; the decode-error enums gain a diagnostic variant.

- Subprocess test-support readiness admits a queued valid signal after sender exit, preventing a false process-group cleanup failure without retrying the test gate.

- The version-one catalog ledger names its executable ordering integration
  target, duplicate-refusal module, and filesystem publication unit-test owner
  instead of absent test files (#148).

- Benchmark report admission refuses identical or conflicting repeated metadata
  coordinates with a typed failure naming the coordinate (issue #142). Complete
  canonical report admission remains in progress. Ordered metadata keys, exact
  headers/catalogs, complete metric widths and canonical unsigned decimals now
  refuse malformed reports while admitting the committed historical fixture.
  Fixed measurement policies and consistent per-row sample counts are admitted
  before publication. Ratios, throughput, percentile order and reused-chunk
  bounds now refuse inconsistent evidence with typed expected/observed failures;
  arithmetic and numeric parsing refuse without approximation. Byte/count
  metrics admit only their portable unsigned 64-bit range; timing and throughput
  retain unsigned 128-bit precision. Publication requires an immutable admitted
  report; refusal preserves the prior artifact and retained recovery stage.
  Direct parser admission enforces the same one-MiB input ceiling as subprocess
  capture before decoding, and preserves UTF-8 error sources. A dedicated
  I/O-free fuzz facade exercises the production parser with a deterministic
  historical seed; seed preparation and campaign discovery include the target.

- The benchmark workload catalog describes current range authentication once
  before output, matching its single-pass metric definitions (#71).

- Public reference range-read documentation describes its single pre-output
  authentication and immutable emission without a second hash (#71).

- Reference reconstruction and range reads authenticate each selected chunk
  once, then emit its immutable stored bytes after all required checks pass.
  Benchmark authenticated-byte counters now count one verification pass.
  Hash-count and exact range-accounting regressions cover issue #71.

- The version-one ledger discloses the pending repository-task sealed-stage
  capability escape (#146) while preserving the immutability requirement (#69).

- The version-one segment ledger points to the existing filesystem-stage
  regression module for exclusive staging and dropped-stage evidence (#69).

- The version-one recovery overview links its implemented transitive
  candidate-view admission to the next-head boundary and requirement anchors (#69).

- Version-one publication documentation assigns unchecked publisher
  construction to the crash harness and fault injection to its decorators (#69).

- Version-one crash documentation identifies its 105 cases as a subset of
  the complete command, which also executes version-two migration cases (#69).

- Version-one recovery documentation distinguishes streamed inventory
  fingerprint evidence from caller-supplied classifier bytes and the segment
  resumer's separate materialization (#69).

- Living version-1 format pages describe implemented initialization,
  platform admission, publication, restart, recovery, and process-death
  evidence rather than completed issue-era plans (#69). Historical issue
  references and existing requirement/test anchors remain available.

- The migration transition-ledger guard rejects noncanonical line endings,
  extra rows, misplaced discard claims, and counterfeit completion postures.
  Recovery posture and namespace interruption checks use their exact columns.
- The independent migration restart model propagates missing occurrence,
  arithmetic, and extent-conversion failures instead of normalizing them.
- Crash-case admission refuses out-of-range migration namespace occurrences
  before child execution; variable segment-record occurrences remain valid.
- Receipt-only migration residue before a complete namespace reports
  `ReceiptBeforeMarker`, preserving the exact missing-prerequisite boundary.
- Migration residue observation rejects non-regular entries with the typed
  kind refusal before opening them, retaining the post-open kind recheck.
- Migration resumption is internal to verified recovery admission; external
  callers cannot bypass current authority verification and residue adoption.

- Version-two reopen compares persisted device and inode coordinates while
  retaining mount identity as same-process migration evidence (#97).
  Simulated-remount reopen and exact moved-root refusals are regression-tested;
  migration record bytes and the forward publication protocol are unchanged.

- Reference staging exposes its fixed buffer/state allowance and measured
  capacity, deduplication, and repeated-content allocation laws (#74).
  Chunk payload limits and separately bounded metadata are documented without
  claiming constant total memory or durability. Source-failure cleanup after
  partial staging preserves committed content and releases staging heap.

- Source-structure admission refuses the nine Rust source basenames prohibited
  by AGENTS.md with a typed repository-relative filename diagnostic (#144).
  Existing filesystem, Python and line-size checks remain in force.

- Benchmark source-identity laws exercise real Git cleanliness independently
  of ambient CPU-model availability; benchmark hardware admission stays strict.

Review corrections to the unreleased retention and migration work above; none
of these shipped in a release.

- Retention and migration crash tasks share the migration repository-task
  constructor after main integration instead of defining it twice (#19).
- Explicit retention recovery verifies the pinned retention and immutable-pool
  directory identities before any recovery effect, preserving retained stage
  evidence when a protocol directory was replaced (#19, PR #99).
- Retention publication reopens the catalog pool entry this store's `HEAD`
  selects, bounded by the head's declared length, and requires it to decode
  to that generation and digest (`CatalogAbsent`, `CatalogRefused`,
  `CatalogChanged`), so a preparation verified before the catalog was lost no
  longer publishes; closure-member segments are documented as not re-read.
- `FilesystemVersionTwoAdmission` retains the `retention`, `roots`, and
  `manifests` capabilities it admitted and hands them to the publication
  authority, and current-state verification requires those names to still
  resolve to the pinned directories (`ProtocolDirectoryReplaced`), so a
  directory swapped in after reopen is neither opened nor published into.
- Migration refuses a version-one store whose `staging` directory holds a
  retained stage, so an interrupted version-one publication is recovered
  before the intent exists instead of being stranded behind the version-two
  markers.
- A retention store already holding more than 4,096 namespace directories
  refuses every publication as `NamespaceCapacity`, including a successor in
  an existing namespace, instead of only refusing the 4,097th directory.
- Retention pool names whose generation component encodes zero refuse as
  noncanonical; root and liveness generations are positive, so the census no
  longer treats an impossible coordinate as a canonical entry.
- An already-committed retry presented over an absent retention head refuses
  as `CommittedRetryOverAbsentHead` instead of the misnamed
  `StaleCommittedRetry`; the successor-over-absent-head law now downcasts to
  `ExpectedCurrentOverAbsentHead`.
- The root-link and namespace-synchronization phases require the root handed
  to them to name the namespace the attempt admitted, refusing with
  `RetentionCurrentStateRefusal::AttemptNamespaceDisagreed` instead of
  synchronizing whatever directory the attempt holds.
- `FilesystemRecoveryStageError::LengthChanged` reports the stage's actual
  on-disk length in `observed` when trailing bytes are found, instead of the
  expected length plus the one byte that detected them.
- Version-two record admission and catalog-head binding carry their decode
  errors as sources: `VersionTwoRecordRefusal` names which of `FORMAT`,
  `migration.intent`, or `migration.receipt` refused and preserves the
  decoder's diagnosis, and `CatalogHeadRefused` carries the
  `PublicationHeadDecodeError`.
- Retention namespace admission refuses with typed
  `RetentionCurrentStateRefusal` variants (`UnknownRetentionEntry`,
  `NonNamespaceEntry`, `NoncanonicalPoolEntry`, `NamespaceCapacity`,
  `NamespaceExpectationViolated`) instead of bare `InvalidData` strings, so
  callers can tell an unknown entry from a full namespace pool.
- Every coordinate a retention publication retains between phases now lives on
  one publication attempt that current-state verification creates and the next
  verification or cleanup discards: a refused verification admits no later
  phase, a stage handle from an interrupted run is never reused, and namespace
  admission refuses a directory the claimed expectation excludes with
  `RetentionCurrentStateRefusal::NamespaceExpectationViolated`.
- An already-committed retention retry reopens the manifest entry and the root
  pool bytes the head selects and refuses absent, changed, or corrupt evidence
  instead of inferring the commit from head agreement alone.
- Retention current-state verification binds this store's catalog `HEAD` to
  the closure's catalog coordinates for every disposition: a preparation built
  from another store's `CatalogSnapshot` refuses before any forward write, and
  an already-committed retry no longer returns a receipt citing a catalog this
  store does not name. Observing the current state also requires the head's
  predecessor digest to equal its manifest's predecessor.
- A successor retention publication reopens the predecessor root the current
  manifest selects, bounded by the root format's maximum encoded length, and
  requires it to decode to exactly that generation and digest; a namespace
  directory alone no longer stands in for an available predecessor.
- Version-two reopen compares the reopened root's device, mount, and file
  identity with the coordinates bound into `migration.intent` and refuses a
  relocated or restored store with
  `FilesystemPlatformAdmissionError::RootIdentityChanged`, matching the
  comparison the migration authority makes before mutation.
- Version-two namespace admission descends into the protocol directories:
  `retention` must hold both immutable pools, `gc` must be empty, and
  `recovery` must hold exactly an empty `dispositions`, matching what the
  migration writer verifies at completion, so post-migration drift refuses at
  admission instead of surfacing later as a pinning failure.
- Retention publication admits the complete `retention` namespace before any
  forward write: only `HEAD`, `roots`, and `manifests` may exist, every
  namespace directory is 64 lowercase hex, and every pool entry is a regular
  `<generation>-<digest>` file with its canonical suffix.
- Existing namespace directories, including recovery-protected orphans, count
  against the 4,096 namespace ceiling, and a candidate whose namespace would
  be the 4,097th refuses before its root stage exists.
- Current-state verification binds on-disk state to the claimed expectation:
  an absent `retention/HEAD` is the empty state only while both pools are
  empty and admits only an initial head with no predecessor; a namespace
  directory must be absent for an `Absent` expectation and present for a
  `Current` one. Every mismatch refuses as recovery-required before any stage
  is written.
- Each retention stage synchronization also synchronizes the `retention`
  directory, so the `root.next`, `manifest.next`, and `head.next` entries are
  durable before the namespace directory, pool links, or head replacement that
  depend on them.
- Every read-side reopen in retention publication and version-two admission
  opens with `O_NONBLOCK`, so a FIFO planted at `retention/HEAD`, `FORMAT`, or
  a pool name refuses by kind instead of blocking under the writer lock.
- A retention stage left behind by a failed write is documented as recovery
  evidence: it is never unlinked, and the next publication refuses until
  recovery classifies it, exactly as the segment-stage doctrine already states.
- The test and repository-task admission bypass probes root identity through a
  lenient path that records an unreported `STATX_MNT_ID` as zero, so the suite
  and crash matrix run on kernels older than 5.8; every production probe still
  refuses without a reported mount identity.
