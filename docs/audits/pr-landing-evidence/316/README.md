# PR 316 transfer timing evidence (#72)

This is timing evidence for the transfer pipeline against a caller-owned copy loop. It is not a performance threshold, and it does not claim a CPU improvement. Under the [owner's ruling on #72](https://github.com/flyingrobots/keep/issues/72#issuecomment-7762503936), the allocation and retention bounds are mandatory and are held by laws. These measurements are mandatory evidence for review. A reproducible regression goes back to the owner for adjudication before merging, and an inconclusive result is reported honestly. The method and the reading are on the [pipeline page](../../../architecture/content-store/pipeline.md#the-cpu-criterion-measured-no-improvement-claimed).

## Coordinates

All runs are at commit `d3eb21fec067d1b76de09a3b20b1a4ddd166aed8` (clean tree), release profile, `rustc 1.96.0 (ac68faa20 2026-05-25)`, `aarch64-apple-darwin`. The host is a MacBookPro18,3 (Apple M1 Pro, 10 cores: 8 performance and 2 efficiency, 16 GiB) on macOS 26.7.3 (25G342). It ran on AC power with the battery charged, low-power mode off, and no thermal or performance warning recorded. No compiler was running. The host was not idle: load averages were 2.6 to 3.8 during the runs, and the busiest other processes were a container VM helper (about 21% of one core), XProtect (about 20%) and desktop applications under 8% each.

## Five-run comparison

The command was `scripts/transfer_pipeline_samples.sh RESULTS_DIR 500 20`. It ran from 2026-12-16T06:51:58Z to 06:58:58Z. Each run times 500 pairs after 20 untimed warmup pairs, for each of read-to-write and copy-to-write at 1 MiB and 4 MiB. Runs 1, 3 and 5 time the pipeline first in each pair; runs 2 and 4 time the copy loop first.

[summary-all.tsv](summary-all.tsv) holds every run's p50, p90, p99 and maximum, in nanoseconds, for both paths and both clocks. `elapsed` is wall-clock time. `process-cpu` is the process CPU clock (user plus system), read independently at the start and end of each sample. The harness is single-threaded, so it is the workload's CPU consumption. All rows are included.

## Raw samples

The five original raw sample files are committed unchanged as `run-N/samples.tsv`. Each file holds 4,000 samples: 500 pairs, of two samples each, for each of the four operation-and-size comparisons, 270 to 274 KB as uncompressed LF text. Each run directory also holds that run's `/usr/bin/time -l` output (`process-time.txt`) and its `uptime` before and after (`load-before.txt`, `load-after.txt`). The per-run `summary.tsv` files are not kept, because `summary-all.tsv` holds the same rows.

The SHA-256 digests below were recorded before the files were committed. Each file was checked against its digest on 2026-12-16, before commit and again after copying it into the repository, and all five matched. The files are the originals the runs wrote, not regenerated measurements. To check them: `shasum -a 256 docs/audits/pr-landing-evidence/316/run-*/samples.tsv`.

| Run (lead) | `samples.tsv` SHA-256 (recorded at measurement, `f46b161a`) | `samples.tsv` BLAKE3 (pinned by law) |
| --- | --- | --- |
| 1 (pipeline) | `d78d49b9de28b40798d932c6859d5bd12a9002df4679bc201c89a83e5ef6ad3b` | `c012efc4aeda18f57a2416d7e4f047f7865a8f3254f7c65315c7ef404923b1a3` |
| 2 (copy loop) | `c0da2010c4ae47393d3b324a8200e29657f51c028f05f29c996518931f3b0acd` | `7d847cdf3ce2f4ea65f813e8f0c4dc26b04f399c5aa22d949d155ded1786ac8d` |
| 3 (pipeline) | `bba1d6973313d709c55472db5f6c36e5d44dcbe9262201fdecbef03f9fc1a89f` | `ffa1a83dc876e9823f454476d0a69253c1de9c72fbdbb00bbe0254e8af9548f3` |
| 4 (copy loop) | `edebe930b6b534a3a24b62a9a211f53c5613013f8a0e8bb913e9e11077331699` | `7cac17965d16027e4e6448924e9e01dd2342c58ec7c51a7dba0d487fbd5b814f` |
| 5 (pipeline) | `d05505a975c7ecbc441d11d76f21a042a6d80998b9b504b3dbd22d606b1c6b58` | `0ee3f39be7ae36fe0582ce03fefef6fceb0d8ac31321e0a1ea107dd4ce18962b` |

The SHA-256 digests were recorded at measurement time, in `f46b161a`. The BLAKE3 digests were computed from the same committed bytes, after those bytes matched the SHA-256 digests. The law `the_committed_raw_samples_are_the_recorded_bytes` in `benchmark/src/transfer_sample_ingress_tests.rs` pins them on every `cargo test -p keep-benchmark`, so any change to a committed sample file, down to one byte, fails it. (SHA-256 is not a workspace dependency; the root crate's BLAKE3 is.) With one elapsed value in run 3 raised by 1 ns, a one-byte change, that law failed and the summary law below still passed.

To recompute the summary from the committed samples:

```sh
cargo run --locked -p keep-benchmark --bin keep-transfer-pipeline-samples -- summarize \
  docs/audits/pr-landing-evidence/316/run-{1,2,3,4,5}/samples.tsv \
  | cmp - docs/audits/pr-landing-evidence/316/summary-all.tsv
```

Its output is byte-for-byte `summary-all.tsv`. The law `the_committed_summary_is_recomputed_byte_for_byte_from_the_committed_samples` in `benchmark/src/transfer_sample_ingress_tests.rs` checks the same thing on every `cargo test -p keep-benchmark`. It catches any sample change that moves a reported p50, p90, p99, maximum or sample count, but not one that leaves them all unchanged. The digest law above catches those. Admission of a sample file is strict: an exact header, seven fields, known names, canonical numbers, one order per file and no repeated pair.

`/usr/bin/time -l` for each whole run process, which includes input generation, publication, warmup and both paths, gave 83.21 to 84.73 s elapsed, 82.55 to 83.38 s user and 0.63 to 1.03 s system.

## Calibration

Testing Standards §16 asks that the measurement distinguish a deliberately worsened build. Three single runs (pipeline first, 200 pairs, 20 warmup pairs) were built from `d3eb21fe` in a scratch worktree, and none of the changes was committed. `control` is the commit unchanged. `worsened-sixteenth` and `worsened-quarter` add one line to `WriteSink::apply` in `src/pipeline/sink.rs`, which only the pipeline's read-to-write uses. That line hashes the first sixteenth (or quarter) of every segment again with BLAKE3 and discards the result:

```rust
std::hint::black_box(blake3::hash(bytes.get(..bytes.len() / 4).unwrap_or_default()));
```

The worsened-sixteenth run came first, then control, then worsened-quarter. They ran from 23:00 to 23:02 local time, with load averages of 2.3 to 3.4. [calibration.tsv](calibration.tsv) holds all three summaries. The calibration runs' raw samples are not committed, so those summaries cannot be recomputed from the repository. Each table below gives the read-to-write pipeline's percentile relative to the same run's copy loop, rounded half up to two decimals. The first table is elapsed time:

| Build | 1 MiB p50 / p90 / p99 | 4 MiB p50 / p90 / p99 |
| --- | --- | --- |
| control | −0.95% / −1.24% / −0.75% | −1.18% / −1.35% / −1.59% |
| worsened-sixteenth | +0.42% / +0.42% / −0.08% | 0.00% / −0.32% / +0.66% |
| worsened-quarter | +3.45% / +4.98% / +6.26% | +3.12% / +3.40% / +5.52% |

The second table is process CPU time:

| Build | 1 MiB p50 / p90 / p99 | 4 MiB p50 / p90 / p99 |
| --- | --- | --- |
| control | −0.95% / −1.16% / −0.71% | −1.20% / −1.33% / −1.56% |
| worsened-sixteenth | +0.42% / +0.43% / −0.06% | +0.00% / −0.45% / +1.20% |
| worsened-quarter | +3.43% / +4.75% / +4.18% | +3.11% / +3.38% / +5.45% |

The harness reports the quarter worsening as a regression at every percentile and both sizes. It only partly resolves the sixteenth worsening: at 1 MiB the p50 and p90 cross over, and at 4 MiB the run is inconclusive. So the measured resolution on this host is a few percent. A difference near 1–2% is at the edge of what this setup can distinguish. Copy-to-write does not use `WriteSink`. In all three builds its pipeline p50 stayed 39–40% below the same run's copy loop, at both sizes. So the worsening moved only the path it touched.

## Calibration of the sample-admission and integrity laws

These laws were added in `efe1313c` and `8389baac`. Each load-bearing assertion was run against a deliberate change, made in the working tree at `8389baac` and reverted afterwards; none of the changes was committed. Changes to the product code are to `benchmark/src/transfer_sample_ingress.rs`. The command was `cargo test -q -p keep-benchmark --locked <test name>`. At `efe1313c` the tests do not compile, because `read_bounded` arrives in `8389baac`. That compilation failure is not calibration evidence and is not counted here.

| Assertion (test) | Deliberate change | Observed failure |
| --- | --- | --- |
| Digest pin (`the_committed_raw_samples_are_the_recorded_bytes`) | One elapsed value in `run-3/samples.tsv` raised by 1 ns: a one-byte data change. The file was restored and its SHA-256 re-verified. | Failed: "committed samples.tsv differs from its pinned BLAKE3 digest". The summary law still passed. |
| Byte bound refuses one byte over (`input_past_the_byte_bound_is_refused_without_being_admitted`, second assertion) | `*total <= limit` became `*total <= limit.saturating_add(1)` (off by one) | Failed at line 175: one byte over was admitted, as `Ok((PipelineFirst, [TransferSample { .. }]))` |
| Same | The bound filter replaced by `\|_total\| true` (no refusal) | Failed at line 175 in the same way |
| Byte bound admits exactly the bound (same test, first assertion) | `*total <= limit` became `*total < limit` | Failed at line 174 with `Err(InputTooLarge { limit: 119 })` |
| Read failure surfaces as `Input` with its source (`a_read_failure_is_refused_with_its_source`) | `next_line` swallowed the I/O error as end of input (`.or_else(\|_\| Ok(None))`) | Failed at line 210 with `Err(MalformedSamples { line: 1, kind: Empty })` |
| Non-canonical pair refused (`each_malformed_field_is_refused_with_its_line_and_kind`, the `01` case) | The pair's `.ok_or(TransferSampleDefect::Number)?` became `.unwrap_or(0)` | Failed with left `None`, right `Some((2, Number))`, naming the `01` line |
| Non-numeric process CPU refused (same test, the `9x` case) | The CPU column's `.ok_or(TransferSampleDefect::Number)?` became `.unwrap_or(0)` | Failed with left `None`, right `Some((2, Number))`, naming the `9x` line |

Two checks are not calibrated, and no test covers them:

- **The line counter's checked increment.** It would overflow only after `usize::MAX` lines, and the 64 MiB byte bound refuses input long before that.
- **`RunCountOverflow` in `write_summary_table`.** It needs `usize::MAX` runs.

Both are unreachable in practice. They are kept as typed refusals instead of saturation, and they are recorded here as uncalibrated.

## The September copy-loop figure

The September divan medians (closed #107 branch, `1dbbf7f`) put the copy loop's copy-to-write at 7.90 ms at 1 MiB. Today the same commit's `benches/transfer_pipeline.rs`, run on this host (`cargo bench --bench transfer_pipeline -- --sample-count 30 copy_to_write`), gives medians of 12.33 ms (copy loop) and 7.561 ms (pipeline) at 1 MiB, and 51.16 ms and 30.3 ms at 4 MiB. Current `main` gives the same in both divan and the sampling harness. So the change in the copy loop's figure did not come from code that changed after `1dbbf7f`. Why the September run recorded 7.90 ms was not determined: its host and conditions were not recorded.

## Observation rule and tolerance

The reading applies one rule: no regression is reported when every p50, p90 and p99 of the pipeline is at or below the same-run baseline in every run, on both clocks. Maxima are reported but not ruled on. Testing Standards §16 asks for declared tolerances, and **no tolerance is declared**. The owner accepts this as an explicit gap. A tolerance is to be set prospectively, before a future benchmark that is meant to adjudicate regressions. None was selected after seeing these results.

## Limits

This is one host and one session, with five runs. It has no confidence intervals and no significance tests. The table values are per-run quantiles, not pooled quantiles. The maxima are noisy on both paths (single spikes of 15 to 83 ms). In runs 3 and 4 the pipeline's read-to-write maximum exceeded the copy loop's. The harness binary links `allocation-counter`'s counting global allocator. Both paths pay its bookkeeping, and its copying `realloc` falls on the copy loop's buffer growth. Divan, which does not link it, agrees within about 4%.
