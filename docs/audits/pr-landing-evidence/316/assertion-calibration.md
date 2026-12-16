# PR 316 assertion calibration ledger (#72)

This ledger records that each new load-bearing assertion in this pull request ran and failed for its intended reason, as Testing Standards §4 requires. It covers the 30 new test functions: allocation and retention (4), distribution and percentiles (5), scheduling and settings (2), TSV output and summaries (3), sample admission and reproduction (14), and the fuzz facade (2). It also covers the `transfer_samples` fuzz target's three oracles and one amended fuzz-registry law. A compilation failure is not calibration evidence. The tests at `efe1313c` do not compile, and that failure is not counted here.

## Method

Every mutation was a deliberate, uncommitted change to the code or data under test, applied one at a time and then reverted. No mutated code was committed.

- **Allocation laws** (`tests/transfer_pipeline_allocation_bound.rs`): the receipts are reused from the commit messages of `97013f75` and `3b3bc924`, where the changes were made in the working tree and restored.
- **Sample-admission mutations marked `8389baac`:** made in the working tree at `8389baac`.
- **All other `keep-benchmark` mutations:** made in an isolated scratch worktree of `fec7876a` at `/private/tmp/keepgates/cal316`. The committed samples were never modified; the data mutations happened only in that scratch copy.

| Mutations | Command | Profile |
| --- | --- | --- |
| `keep-benchmark` | `cargo test -q -p keep-benchmark --locked --lib <test>` | Debug |
| Allocation laws (`97013f75`) | `cargo test --locked --test transfer_pipeline_allocation_bound` | Debug and release |
| Copy-loop control (`3b3bc924`; re-run on `5f69f17a`, rustc 1.96.0) | `cargo test --locked --test transfer_pipeline_allocation_bound a_caller_owned`, with and without `--release` | Debug and release |

**Restored GREEN.** After each batch, the scratch worktree was clean and `cargo test -p keep-benchmark` passed 40 of 40. The working tree at `8389baac` was restored and its SHA-256 re-verified. The allocation laws passed in debug and release at `8389baac`, and nothing they cover has changed since.

## Ledger

| Test (assertion) | Source | Mutation | Observed failure of the named assertion |
| --- | --- | --- | --- |
| `read_to_write_allocates_nothing_at_the_tested_blob_sizes` (delivered bytes equal the published input) | `97013f75` | The transfer delivers zeros of the right length | "read-to-write delivered other bytes than were published at these blob sizes" `[1048576, 4194304, 16777216]` |
| Same (nothing allocated, during or after) | `97013f75` | The transfer keeps 64 bytes per segment; separately, it copies each segment | "read-to-write allocated at these (blob bytes, allocated bytes)" `[(1048576, 896), (4194304, 3648), (16777216, 14144)]`; the copy allocated the blob's length at each size |
| `copy_to_write_holds_its_transient_allocation_under_one_bound_at_the_tested_blob_sizes` | `97013f75` | The copy holds one extra maximum chunk; separately, it buffers the blob and then frees it | "exceeded the 393216-byte bound" `[(1048576, 521736), (4194304, 521776), (16777216, 521640)]`; for the buffer, `[(1048576, 2356744), …, (16777216, 33813928)]` |
| `copy_to_write_leaves_only_the_blob_and_its_bookkeeping_allocated_at_the_tested_blob_sizes` | `97013f75` | The copy keeps 64 bytes per read; separately, it keeps a whole-blob copy | Retained `(1048576, 1062640, 1056768)`, `(4194304, 4239984, 4214784)` and `(16777216, 16951048, 16846848)`; the kept copy retained 2,102,448 / 8,399,472 / 33,589,320 |
| `a_caller_owned_copy_loop_holds_the_whole_blob_at_every_blob_size` | `3b3bc924`; re-run on `5f69f17a` | The control was routed through `copy_layout` instead of an owned buffer | "the copy loop held 259592 transient bytes moving 1048576 bytes". Re-run in debug and in release: line 242, the same message in both, with `AllocationInfo { …, bytes_current: 1053872, bytes_max: 1313464 }`; restored, the four laws passed in both profiles |
| `percentiles_are_nearest_rank_samples_of_one_hundred_values` | `fec7876a` | P1: nearest-rank index one too high (`checked_add(99)` became `checked_add(100)`) | Got `{p50: 51, p90: 91, p99: 100}`, expected `{50, 90, 99}` |
| `percentile_rank_rounds_up_rather_than_interpolating` | `fec7876a` | P2: floor instead of ceiling (`checked_add(0)`) | Got `{p50: 300, p90: 600, p99: 600}`, expected `{400, 700, 700}` |
| `one_sample_is_every_percentile` (value assertion) | `5f69f17a` | The summary reported `p90 + 1`, a value that is not a sample | Line 49: `left: Distribution { p50: 42, p90: 43, p99: 42, maximum: 42 }`, `right: … p90: 42 …`. Earlier, at `fec7876a`, mutation P2 made the act refuse with `Err(Percentile { … cannot combine 50 and 100 })` before the assertion ran; that refusal is also a defect this test guards |
| `the_maximum_is_the_largest_sample_beyond_p99` (p99 = 198) | `fec7876a` | P1 | Got 199, expected 198 |
| Same (maximum is the largest sample) | `fec7876a` | D1: maximum taken as `p99.min(maximum)` | Got 198, expected `u128::MAX` |
| `an_empty_distribution_is_refused` | `fec7876a` | D2: the empty-input refusal removed | The `matches!(…, Err(EmptyDistribution))` assertion failed |
| `every_pair_runs_the_lead_path_first_at_every_length_and_operation` (schedule) | `fec7876a` | S4: copy-loop-first order no longer leads with the copy loop | The coordinates began `(1048576, ReadToWrite, Pipeline, 0)`, expected `CopyLoop` first |
| Same (elapsed time is recorded) | `fec7876a` | S5: elapsed time forced to 0 | `assertion failed: samples.iter().all(\|sample\| sample.elapsed_ns > 0)` |
| `sample_settings_refuse_counts_outside_their_bounds` (zero refused) | `fec7876a` | S1: `samples == 0` check removed | The `new(0, 0)` assertion failed |
| Same (100,001 refused) | `fec7876a` | S2: sample bound doubled | The `new(100_001, 0)` assertion failed |
| Same (warmup 10,001 refused) | `fec7876a` | S3: warmup bound doubled | The `new(1, 10_001)` assertion failed |
| `raw_samples_are_written_in_the_order_they_were_taken` (row count) | `fec7876a` | R7: first sample row dropped | Got 32, expected 33 |
| Same (first rows: column order and row order) | `fec7876a` | R1: elapsed and CPU columns swapped; R2: rows reversed | R1 wrote `…\t0\t53\t103`, expected `…\t0\t103\t53`. R2's first row was `4194304 copy-to-write copy-loop 3` |
| `the_summary_labels_elapsed_and_process_cpu_time_separately` (row count) | `fec7876a` | R8: second input length dropped | Got 9, expected 17 |
| Same (first rows: clock labels and path order) | `fec7876a` | R3: clocks swapped between labels; R4: paths reversed | R3 gave `elapsed … 51 53 53 53`, expected `101 103 103 103`. R4's first row was `copy-loop elapsed` |
| Same (last row) | `fec7876a` | R9: operations reordered at 4 MiB only | Got `4194304 read-to-write copy-loop process-cpu …`, expected `copy-to-write` |
| `a_workload_without_samples_refuses_the_summary` | `fec7876a` | R5: empty workloads skipped instead of refused | The `matches!(…, Err(EmptyDistribution))` assertion failed |
| `the_committed_summary_is_recomputed_byte_for_byte_from_the_committed_samples` | `fec7876a` | R6: runs numbered from 0 | "recomputed summary differs from summary-all.tsv" |
| Same | `fec7876a` (scratch data) | Run 3's first elapsed value changed from 6285167 to 9285167 | "recomputed summary differs". The recomputed run-3 1 MiB read-to-write pipeline elapsed p99 is 6,749,083 ns, against 6,613,542 committed. p50 6,092,000, p90 6,228,750 and max 9,433,750 are unchanged. |
| `a_valid_record_is_admitted_with_its_order` (order) | `fec7876a` | I1: admission always returns copy-loop-first | Got `"copy-loop-first"`, expected `"pipeline-first"` |
| Same (sample count) | `fec7876a` | I2: each sample pushed twice | Got 2, expected 1 |
| `a_wrong_or_missing_header_is_refused_on_line_one` (empty input) | `fec7876a` | I3: a missing header reported as `Empty` | Got `Some((1, Empty))`, expected `Some((1, Header))` |
| Same (a sample line as header) | `fec7876a` | I4: header comparison disabled | Got `Some((1, Empty))`, expected `Some((1, Header))` |
| `a_header_without_samples_is_refused` | `fec7876a` | I5: an empty file admitted as pipeline-first | Got `None`, expected `Some((1, Empty))` |
| `each_malformed_field_is_refused_with_its_line_and_kind` (seven fields) | `fec7876a` | I6: field-count defect reported as `Number` | Got `Some((2, Number))`, expected `FieldCount` |
| Same (order) | `fec7876a` | I7: order defect reported as `Operation` | Got `Some((2, Operation))`, expected `Order` |
| Same (input length) | `fec7876a` | I8: any input length admitted | Got `None` for `1000`, expected `InputLength` |
| Same (operation) | `fec7876a` | I9: operation defect reported as `Path` | Got `Some((2, Path))`, expected `Operation` |
| Same (path) | `fec7876a` | I10: path defect reported as `Operation` | Got `Some((2, Operation))`, expected `Path` |
| Same (elapsed `0100`) | `fec7876a` | I11: leading-zero check removed | Got `None`, expected `Number` |
| Same (elapsed `+100`) | `fec7876a` | I12: all-digits check removed | Got `None`, expected `Number` |
| Same (pair `01`) | `8389baac` | The pair's refusal became `.unwrap_or(0)` | Got `None`, expected `Some((2, Number))` |
| Same (process CPU `9x`) | `8389baac` | The CPU refusal became `.unwrap_or(0)` | Got `None`, expected `Some((2, Number))` |
| `a_second_order_in_one_file_is_refused` | `fec7876a` | I13: mixed-order check disabled | Got `None`, expected `Some((3, MixedOrder))` |
| `a_repeated_pair_index_is_refused` | `fec7876a` | I14: duplicate check disabled | Got `None`, expected `Some((3, DuplicatePair))` |
| `the_committed_raw_samples_are_the_recorded_bytes` | `8389baac` (data) | One elapsed value in run 3 raised by 1 ns | "differs from its pinned BLAKE3 digest"; the summary law still passed |
| `input_past_the_byte_bound_is_refused_without_being_admitted` (one byte over) | `8389baac` | The bound off by one (`<= limit + 1`); separately, the bound removed | Line 175: `Ok((PipelineFirst, [..]))` admitted |
| Same (exactly the bound admitted) | `8389baac` | `<= limit` became `< limit` | Line 174: `Err(InputTooLarge { limit: 119 })` |
| `a_read_failure_is_refused_with_its_source` | `8389baac` | The I/O error swallowed as end of input | Line 210: `Err(MalformedSamples { line: 1, kind: Empty })` |

## Review round: CRLF byte bound and fuzz target

These rows calibrate the assertions added for the two review threads, in `b1a240eb` (the CRLF byte bound) and `5068c209` (the fuzz target). Every mutation was made in the working tree at those commits and reverted with `git checkout`, or restored from a copy and compared with `cmp`. No mutated code was committed.

| Mutations | Command | Profile |
| --- | --- | --- |
| Byte bound | `cargo test -p keep-benchmark --locked --lib byte_bound` | Debug |
| Fuzz facade | `cargo test -p keep-benchmark --features transfer-sample-fuzz --locked --lib fuzz_facade` | Debug |
| Fuzz registry | `cargo test --locked -p xtask fuzz_campaign::target` | Debug |
| Fuzz oracles | `cargo +nightly-2026-07-24 fuzz build transfer_samples`, then the binary run on one seed | cargo-fuzz release with ASan |

**Restored GREEN.** After the batch, the tree matched `5068c209`. `cargo test -p keep-benchmark --all-features --locked` passed 45 of 45, `cargo test --locked -p xtask --all-features` passed 583 of 583, and the rebuilt fuzz binary replayed all 179 corpus inputs without a failure. After the review fix's mutations, the tree matched that fix's commit and the same suites passed.

| Test (assertion) | Source | Mutation | Observed failure of the named assertion |
| --- | --- | --- | --- |
| `crlf_input_cut_by_the_byte_bound_is_refused_not_truncated` | `3144877a` (the unfixed parent, with the test added) | None: this is the defect the review reported, observed RED before the fix | `Ok(173)`: the final `90` was admitted as `9` |
| Same | `b1a240eb` | The bound filter removed; separately, `<= limit` became `<= limit + 1` | `Ok(173)` both times |
| `lf_input_cut_mid_number_by_the_byte_bound_is_refused` | `b1a240eb` | The bound filter removed; separately, `<= limit + 1` | `Ok(172)` both times. This law passed on the unfixed parent too; it guards LF input, which was never undercounted |
| `crlf_input_of_exactly_the_byte_bound_is_admitted_whole` (admitted, explicit `assert!` since the review fix) | Review fix on `7f71956b` | `<= limit` became `< limit` | Line 271: "input of exactly the bound was refused: Some(InputTooLarge { limit: 177 })". At `b1a240eb` this failed only by the `?` act refusal, `Error: InputTooLarge { limit: 177 }`; that observation is superseded |
| Same (values `[90, 90]`) | `b1a240eb`; re-observed on the review fix | Admission kept only the first digit of process CPU | Line 278: `left: [9, 9]`, `right: [90, 90]` |
| `input_past_the_byte_bound_is_refused_without_being_admitted`, re-observed | `b1a240eb` | `<= limit + 1`; separately, `< limit` | Line 175: `Ok((PipelineFirst, [..]))`; line 174: `Err(InputTooLarge { limit: 119 })` |
| `the_fuzz_facade_admits_a_committed_run_at_its_exact_length` (admitted, explicit `assert!` since the review fix) | Review fix on `7f71956b` | The bound check `<= limit` became `< limit`; separately, the facade used `limit - 1` | Line 19: "a committed run of exactly the bound was refused: Some(InputTooLarge { limit: 270184 })"; with `limit - 1`, the same message with `limit: 270183`. At `5068c209` this failed only by the `?` act refusal; that observation is superseded |
| Same (rewrites to its bytes) | `5068c209` | `write_samples` dropped the last sample | "admitted run did not rewrite to its bytes" |
| `the_fuzz_facade_refuses_a_committed_run_one_byte_past_its_bound` | `5068c209`; re-observed on the review fix | The facade used `limit + 1` | Line 40: `Ok(())` |
| `checked_in_harness_set_is_exact_and_sorted` (amended to list `transfer_samples`) | `3144877a` with the amended law, before the target existed | None: observed RED before the target was added | `left` lacked `"transfer_samples"` |
| Fuzz oracle: admitted input within the bound | `5068c209` | `b1a240eb`'s raw byte count reverted to the stripped count plus one, seed `crlf-cut-by-bound` | Line 20: "admitted 177 bytes past a 173-byte bound" |
| Fuzz oracle: a rewrite is admitted again | `5068c209` | The written header gained a trailing tab, seed `committed-run` | Line 26: "a rewritten record was refused" |
| Fuzz oracle: the rewrite is a fixed point | `5068c209` | `write_samples` dropped the last sample, seed `committed-run` | Line 28: "a rewritten record did not rewrite identically" |

The facade laws' first RED was a compilation failure, because the function did not exist yet. It is not counted; the mutations above are the evidence.

## Review round: field slots, copy-loop profile, single-sample value

These rows were recorded on `5f69f17a` and its fix, `23605872`, with rustc 1.96.0. Each mutation was made in the working tree, then restored from a copy. Restored GREEN: `cargo test -p keep-benchmark --locked` passed 44 of 44, and the allocation laws passed in debug and release.

| Test (assertion) | Source | Mutation | Observed failure of the named assertion |
| --- | --- | --- | --- |
| `a_line_of_many_fields_is_refused_without_memory_per_field` (peak allocation) | `5f69f17a` (the unfixed parser, with the test added) | None: the unbounded field collection the review reported, observed RED before the fix | "admitting a 1000000-tab line held 26165889 bytes at its peak, above 4000000" |
| Same (refused as `FieldCount` on line 2) | `23605872` | The eighth-field check removed | `Some(Err(MalformedSamples { line: 2, kind: Order }))` |

## Incidental assertions

These assertions are not load-bearing for a claim and were not calibrated:

- `assert_eq!(receipt.bytes(), length)` in `read_to_write_allocates_nothing_at_the_tested_blob_sizes`. It guards the receipt; the byte comparison above carries the delivery claim.
- `assert_eq!(receipt.target(), blob.target())` in the transient and retained laws. It guards that the copy happened; the allocation assertions carry the bounds.
- `assert!(outcome.is_ok())` in `written`, the helper in `transfer_record_tests.rs`. It is a setup check that writing to memory works.
- `assert!(written.is_ok())` in `rewrite`, the helper in `fuzz/fuzz_targets/transfer_samples.rs`. It is a setup check that writing to memory works.

## Uncalibratable

These two refusals have no test, and their reason is stated:

- **The line counter's checked increment in sample admission.** It overflows only after `usize::MAX` lines, and the 64 MiB byte bound refuses long before that.
- **`RunCountOverflow` in `write_summary_table`.** It needs `usize::MAX` runs.

Both are kept as typed refusals instead of saturating arithmetic.

## Counts

| Class | Count |
| --- | --- |
| Load-bearing assertions recorded with the named assertion failing | 56 (5 allocation, 6 distribution, 5 scheduling and settings, 6 TSV output, 27 admission and reproduction, 3 fuzz facade, 1 fuzz registry, 3 fuzz oracles) |
| Act refusal only, value assertion not executed | 0 (`one_sample_is_every_percentile` now fails its value assertion; its earlier act refusal is kept as a second observation) |
| Incidental, not calibrated | 5 |
| Uncalibratable, with a reason | 2 (no tests) |
