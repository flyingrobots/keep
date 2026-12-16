# Transfer Pipeline

The transfer pipeline moves authenticated bytes out of any
[content-store port](README.md) view in bounded memory, and moves a blob
between two stores without buffering it. It is the adapter the read cores
already implied: they emit each verified chunk as one borrowed slice, and
the pipeline turns that slice into a segment the sink applies exactly once.

## Read-to-write: `transfer_*`

`transfer_layout`, `transfer_blob`, `transfer_range`, and
`transfer_layout_range` take a `ContentReads` view, a `TransferSink`, and
`TransferBounds` (a `TransferWindow` and a `CancellationSignal`). The view
runs its own read core, whose laws are unchanged: every chunk is
authenticated before its first byte is emitted, an exact layout never
substitutes another, a range emits exactly the requested bytes. The
pipeline's writer receives each emitted slice and hands it to the sink as
a `TransferSegment` (index, logical offset, borrowed bytes) without a
copy. Every `window` segments the sink is asked to `acknowledge`; after
the last segment it is asked to `complete`. The receipt carries the view's
own read receipt plus the segments, bytes, and acknowledgements the sink
took.

The signal is consulted before every segment. Cancellation stops the
transfer with `TransferError::Cancelled { segments, bytes }`: what the
sink already applied is stated, and nothing about it is called success. A
sink refusal is `TransferError::Sink`; a view refusal is
`TransferError::Read`. No variant claims the sink is empty.

`WriteSink<W: Write>` is the sink over any writer. It applies segments
exactly once in index and offset order, refusing a repeat or a gap with
`WriteSinkError::OutOfOrder`, and flushes on every acknowledgement. A
caller with a stricter durability standard implements `TransferSink`
itself.

## Copy-to-write: `copy_layout`

`copy_layout(source, layout_id, destination, limits)` copies one
committed layout from a `TransferSource` into a `ContentStaging`
destination. The source streams the layout's chunks through a pull reader
that looks each chunk up by identity in the view's own immutable bytes and
authenticates it as it is first served; a chunk that does not hash to its
identity stops the stream at that chunk with
`TransferSourceError::ChunkIdentityMismatch`. The destination stages the
stream with `stage_expected`, so it recomputes the complete identity and
refuses a mismatch before anything becomes visible, then commits. The
blob is never held whole: the source lends one chunk at a time and the
destination holds its own staging scratch.

`ReferenceStore` and `DurableSnapshot` implement `TransferSource`; only
`ReferenceStore` implements `ContentStaging` until durable ingestion lands
(#82), so every copy currently lands in reference memory.

## Evidence

- `src/adapters/reference/pipeline_law_tests.rs`: every verified slice
  reaches the sink in order; ranges transfer exactly; a window of one acknowledges every
  segment; a sink that fails mid-window and a cancellation each yield no
  receipt while the partial prefix is exactly what the sink applied; copy
  between reference stores round-trips; an absent layout and a staging
  refusal commit nothing. These laws need a store that stages and commits,
  so they live beside the reference store: `src/pipeline` is governed by
  the import-direction law and names no storage adapter.
- `src/pipeline/sink/order_tests.rs`: a write sink refuses out-of-order
  and repeated segments.
- `src/adapters/retention/durable_transfer_law_tests.rs`: a durable
  snapshot of the migrated one-zero corpus copies its exact layout into a
  reference store, transfers its authenticated byte into a sink, and refuses
  an absent layout with `TransferSourceError::LayoutMissing` before staging.
- `src/authenticated_read/chunk_reader.rs`: the pull reader serves every chunk
  across small reads and refuses at the boundary of a chunk that does not
  hash to its identity.
- `tests/transfer_pipeline_memory.rs`, against the library as shipped:
  read-to-write allocates nothing beyond the sink for a 1 MiB blob
  (`AllocationInfo::default()`), and copy-to-write allocates fewer total
  and fewer peak bytes than a caller-owned copy loop that reconstructs
  into a buffer and stages the buffer.
- `tests/transfer_pipeline_allocation_bound.rs`, against the library as
  shipped, at 1 MiB, 4 MiB and 16 MiB: read-to-write delivers the published
  bytes and allocates nothing beyond the sink, during the transfer or after
  it; copy-to-write's transient allocation stays under one bound of 393,216
  bytes; what copy-to-write leaves allocated is the blob plus a stated
  slack; and a caller-owned copy loop, measured the same way as the
  positive control, holds at least the whole blob at every size.
  [Transient and retained
  allocation](#transient-and-retained-allocation) gives the measurements
  and the bounds' derivation.
- `benches/transfer_pipeline.rs` (`cargo bench --bench transfer_pipeline`)
  times read-to-write and copy-to-write through the pipeline against the
  caller-owned copy loop at 1 MiB and 4 MiB. [The CPU
  criterion](#the-cpu-criterion-measured-no-improvement-claimed) records
  what it measured.

## Transient and retained allocation

Transient allocation is an operation's peak allocation minus what is still
held when it returns: what the operation needed in passing. Retained
allocation is what is still held when it returns. A `ReferenceStore`
destination keeps the whole blob in memory, so the retained bytes grow with
the blob by design.

What the laws and measurements establish:

> At 1, 4 and 16 MiB, read-to-write allocated nothing beyond the sink, and copy-to-write's measured peak allocation less retained allocation remained below 393,216 bytes. Additional measurements at 32, 64, 128 and 256 MiB remained below that ceiling. A single release measurement at 1 GiB reached 628,136 bytes. These measurements do not establish size-independent working memory. The retained-allocation laws enforce the documented destination storage and bookkeeping bound at the tested sizes. The stronger transient-allocation requirement remains open under #72.

The retained-allocation law is needed because the transient is a
difference: memory a pipeline kept would be subtracted out of it.

Measured on 2026-12-05 with `allocation-counter` 0.8.1 through the public
API, release profile, one run per size (allocation counts are deterministic
for a fixed input, and the laws see the same figures in debug), on an Apple
silicon laptop (Apple M5 Pro, macOS 27, arm64). The input is the
deterministic byte stream the memory tests use.

| Blob | Read-to-write allocation | Copy-to-write transient | Copy-to-write retained beyond the blob | Caller-owned copy loop transient |
| --- | ---: | ---: | ---: | ---: |
| 1 MiB | 0 bytes | 259,592 bytes | 5,296 bytes | 1,691,432 bytes |
| 4 MiB | 0 bytes | 259,632 bytes | 10,864 bytes | 5,986,992 bytes |
| 16 MiB | 0 bytes | 259,496 bytes | 34,888 bytes | 23,168,936 bytes |
| 32 MiB | 0 bytes | 257,976 bytes | 68,552 bytes | 46,076,856 bytes |

Read-to-write retains nothing: its law requires every allocation counter,
including bytes still held, to be zero.

**The transient bound.** Through 256 MiB, copy-to-write's transient is the
destination's scratch for one chunk: a chunk is at most
`FastCdc::MAXIMUM_CHUNK_LENGTH`, 262,144 bytes, and the measurements sit
just under that. The law's bound is one and a half maximum chunks, 393,216
bytes: half a chunk above the measurement, and below the 521,700 bytes of a
pipeline that holds one more maximum chunk while staging. The bound is not
independent of blob size. The destination also holds per-chunk bookkeeping
only for the duration of the copy. Until #447 the detector span list did
this: the reference staging collected one `ChunkSpan` per chunk, and layout
admission held it until `AdmittedLayout::from_spans` converted it. Staging now
admits each span into the retained entry list as it is cut, so that list is
gone; the entry list's own geometric growth is still a transient term that
grows with the chunk count, up to the caller's entry limit, until #448 stores
entries in fixed-size blocks. The figures below predate #447. A single release
measurement on 2026-12-16 (Apple M1 Pro, `5f69f17a` with the law's sizes
changed locally) found 257,976, 259,352, 249,800 and 251,080 bytes at 32, 64,
128 and 256 MiB, then 628,136 bytes at 1 GiB, above the 393,216-byte
ceiling. The ceiling therefore holds at the tested sizes (1, 4 and 16 MiB)
and was observed through 256 MiB; it is not a size-independent bound.

The figures above predate #449 and #459. Until then every commit, including the one at the end of a copy, moved each staged chunk into the destination's own map, allocating one new map entry per unique chunk while the staging map's nodes were still being freed: a second copy of the per-unique-chunk index (about 48 bytes per chunk in the staging map; the commit allocated 24,280, 91,224 and 356,472 bytes at 221, 893 and 3,561 unique chunks). Staging now builds its chunk set from individually boxed nodes of a balanced tree, and commit moves those nodes into the destination's chunk index without allocating ([rationale](../../../src/adapters/reference/rationale.md)); `tests/reference_commit_memory.rs` holds the commit to 1,808 bytes measured (4,096 allowed) at 221, 893 and 3,561 unique chunks. That law measures only `StagedBlob::commit` into the empty store that did the staging; it does not run `copy_layout` and does not commit into a populated store. The span list and layout terms above are unchanged; the copy transient has not been remeasured at 1 GiB since.

**The retained bound.** The destination keeps every byte of the blob once,
plus bookkeeping for each chunk and the layout: 0.51, 0.26 and 0.21 percent
of the blob at 1, 4 and 16 MiB. The law allows the blob's length plus a
slack of the length over 256 (0.39 percent) plus 4,096 bytes: 8,192, 20,480
and 69,632 bytes at the three sizes, between one and a half and two times
the measurement.

The 32 MiB row was measured once and is not part of the permanent laws,
which stop at 16 MiB to keep their memory and time small. The figures are
requested allocation sizes on a 64-bit target and are expected to be the
same on Linux; that has not been measured, and the hosted Linux run of
these laws is the check.

The laws were calibrated against a pipeline changed in each of these ways,
in debug and in release, and restored after each. Every row failed at all
three sizes; the figures are for 1, 4 and 16 MiB.

| Pipeline changed to | Law that failed | Observed |
| --- | --- | --- |
| Keep 64 bytes per read in `copy_layout` | Retained | 1,062,640, 4,239,984 and 16,951,048 retained against bounds of 1,056,768, 4,214,784 and 16,846,848 |
| Buffer the whole blob in `copy_layout` and keep a copy of it | Retained and transient | 2,102,448, 8,399,472 and 33,589,320 retained |
| Hold one extra maximum chunk while staging | Transient | 521,736, 521,776 and 521,640 against 393,216 |
| Buffer the whole blob in `copy_layout`, then free it | Transient | 2,356,744, 8,648,240 and 33,813,928 against 393,216 |
| Keep 64 bytes per segment in the transfer writer | Read-to-write | 896, 3,648 and 14,144 bytes allocated |
| Copy each segment in the transfer writer | Read-to-write | the blob's length allocated at each size |
| Deliver zeros of the right length to the sink | Read-to-write | other bytes than were published, at each size |

The copies and kept allocations were made opaque to the optimizer with
`std::hint::black_box`: in a release build it removes a segment copy that
nothing observes, and such a build really allocates nothing.

**Blind spot.** Peak minus retained cannot detect a whole-blob temporary
buffer allocated and freed before staging begins: its peak, about the
blob's length, sits under the staging peak (the retained blob plus the
scratch), so neither the transient law nor the retained law fails. The
calibration row "buffer the whole blob, then free it" fails only because
that buffer is still live while the destination stages. The laws do not
rule out the earlier pattern, and the positive control is caught only
because its buffer is held during staging. The stronger measurement
obligation transfers to #422.

## The large-input lane

The large-input lane runs the allocation laws at sizes too large for the default suite. It is the `Large-input release lane` job in [CI](../../../.github/workflows/ci.yml), on every pull request and every push to `main`, and its budget, owner and enforcement are in the [enforcement profile](../../testing/enforcement.md#large-input-release-lane). One switch selects it, the `large-input-lane` cargo feature:

```text
cargo test --release --locked --features large-input-lane --test large_input_lane -- --test-threads=1
```

This is the command CI runs and the budget is measured with; CI only wraps it in `/usr/bin/time --verbose` to report wall time and peak memory. `--test-threads=1` is part of the budget profile, not of the selection: without it the laws run in parallel, finish sooner and peak at 2.38–3.47 GB instead of about 1.4 GB locally, so measurements taken that way are not comparable with the budget.

Without the feature the target `tests/large_input_lane.rs` does not exist: named explicitly, cargo refuses with the feature it requires, and an unfiltered `cargo test` does not build it, so it never reports as zero passing tests. In a debug build every lane law is ignored with that command as its reason, so `cargo test --all-features` in debug lists them as ignored. The release test steps of the `Rust quality gates` and `Native macOS storage` jobs name every feature except this one, so only the lane job runs the laws in CI.

The lane calls the same law bodies as the default targets, from `tests/support/transfer_allocation_laws.rs` and `tests/support/detector_allocation_law.rs`, so the bounds and oracles above apply unchanged:

| Law body | Default target sizes | Lane sizes |
| --- | --- | --- |
| Read-to-write allocates nothing | 1, 4 and 16 MiB | 64 and 256 MiB |
| Copy-to-write transient under 393,216 bytes | 1, 4 and 16 MiB | 64 and 256 MiB |
| Copy-to-write retains only the blob and its bookkeeping | 1, 4 and 16 MiB | 64 and 256 MiB |
| Caller-owned copy loop holds the whole blob (positive control) | 1, 4 and 16 MiB | 64 and 256 MiB |
| Detector allocates nothing, pseudo-random input | 16 KiB, 1 MiB and 4 MiB, one feed | 256 MiB and 1 GiB, 1 MiB feeds |
| Detector allocates nothing, high-chunk-count family | none | 1 GiB: 62,987 repetitions of a 17,047-byte block, each one chunk |

At the lane sizes on 2026-12-16 (release, Apple M1 Pro), copy-to-write's transient measured 259,352 bytes at 64 MiB and 251,080 bytes at 256 MiB, and it retained 134,088 and 527,400 bytes beyond the blob against slacks of 266,240 and 1,052,672. The copy transient law does not run at 1 GiB, where it measured 628,136 bytes, above its bound: #422 retires that law rather than the lane carrying it as a known failure.

The inputs come from `tests/support/large_input_sources.rs`. `XorshiftReader` streams the pseudo-random bytes the default laws use without allocating, and `RepeatingPatternReader` repeats a borrowed block. The high-chunk-count family repeats the first FastCDC chunk of the xorshift stream from a committed seed. A first chunk repeats as one chunk only when the block's first byte satisfies the detector's mask where the original next byte did, so the seed was chosen for that property, and the builder refuses if the detector's first cut no longer matches the committed length. Chunk count then grows with the repetitions while the unique content stays one block.

### Adding a law to the lane

Issues #422 (copy-to-write working memory) and #423 (production ingest working memory) add their laws as part of their own acceptance:

1. Put the law body in `tests/support/`, parameterized by size, and call it from a default target at sizes that keep the default suite fast.
2. In `tests/large_input_lane.rs`, declare the support module with `#[path]` and add one line: `lane_law!(<law name> => <body>(&<lane sizes>));`. The macro makes it a release test that is ignored in debug.
3. Run the lane command in release, and record the law's wall time and peak memory against the budget in the [enforcement profile](../../testing/enforcement.md#large-input-release-lane). A law that would push the lane past its budget changes the budget there, with measurements, in the same pull request.

The CI job's commands do not change when a law joins: they run the whole target.

**Limitation.** Protocol-maximum chunk counts through the detector need at least 16 GiB of input and are out of reach of a hosted runner; #445 and #448 own synthetic largest-layout laws.

## The CPU criterion: measured, no improvement claimed

The task's acceptance asked for a benchmark showing lower CPU and lower allocation than a caller-owned copy loop. The [owner's ruling on #72](https://github.com/flyingrobots/keep/issues/72#issuecomment-7762503936) supersedes the CPU half of the [earlier amendment](https://github.com/flyingrobots/keep/issues/72#issuecomment-7440963966) and states the closure criteria:

- **Allocation and retention bounds are mandatory.** Transient allocation must remain bounded independently of blob size, and retained allocation must remain within the documented destination storage and bookkeeping bound. Both require calibrated, falsifiable laws. The retained bound is enforced at the tested sizes, 1, 4 and 16 MiB, by `tests/transfer_pipeline_allocation_bound.rs`. The size-independent transient requirement is not met: the transient ceiling holds at the tested sizes, but a release measurement at 1 GiB exceeds it, and the laws cannot see a whole-blob buffer freed before staging. That requirement remains open under #72; this pull request does not close #72 (see [above](#transient-and-retained-allocation)):
  - `copy_to_write_holds_its_transient_allocation_under_one_bound_at_the_tested_blob_sizes` holds the transient ceiling at the tested sizes only.
  - `copy_to_write_leaves_only_the_blob_and_its_bookkeeping_allocated_at_the_tested_blob_sizes` holds the retained bound: the blob's length plus the length over 256 plus 4,096 bytes.
  - `read_to_write_allocates_nothing_at_the_tested_blob_sizes` holds read-to-write to zero for both.
  - The changed pipelines listed there calibrated these laws: each one fails at least one of them. None of them is a whole-blob buffer freed before staging, which the laws cannot detect.
- **Performance measurements are mandatory evidence for review**, in the form described below. They report elapsed time and CPU consumption separately. The CPU consumption is measured independently of elapsed time, per sample.
- Overlap between the minimum and maximum of two paths is not an acceptance rule.
- No CPU improvement is claimed.
- A reproducible regression goes back to the owner for adjudication before merging.
- Inconclusive measurements are reported honestly and do not on their own prevent closure.

Both paths authenticate every byte; the pipeline removes a buffer, not that work.

### How it is measured

The ruling fixes the shape of the measurement. It is five controlled runs, each against a same-run baseline, at 1 MiB and 4 MiB for both operations. Read-to-write (`transfer_layout` into a `WriteSink`) is compared against reconstructing into a caller-owned buffer and writing it. Copy-to-write (`copy_layout`) is compared against reconstructing into a caller-owned buffer and staging it. `keep-transfer-pipeline-samples` (`benchmark/src/bin/transfer_pipeline_samples.rs`) runs the four workloads of `benches/transfer_pipeline.rs` on the same deterministic inputs. Each comparison publishes its input once, runs untimed warmup pairs, then times pairs: the run's lead path first and the other path second. `scripts/transfer_pipeline_samples.sh` performs the five runs. Runs 1, 3 and 5 put the pipeline first, and runs 2 and 4 put the copy loop first. The script records the commit, machine, CPU, OS, toolchain, power state and host load. Every timed iteration checks its output (the delivered length, or the published `BlobId`), and a mismatch refuses the run.

Each sample records two clocks over the same interval, and they are reported separately:

- **Elapsed** is wall-clock time from `Instant`.
- **Process CPU** is the harness process's CPU clock (`CLOCK_PROCESS_CPUTIME_ID`, user plus system), read through `cpu-time`. It is read at the start and end of every sample, independently of the wall clock. The harness is single-threaded and runs nothing else while a sample is timed, so the process CPU over the interval is the workload's CPU consumption.

`/usr/bin/time -l` also wraps each whole run. That figure includes setup and both paths, so it is a cross-check and is not attributed to either path.

Percentiles are exact nearest-rank values. For `n` samples sorted ascending, percentile `p` is the sample at rank `ceil(p × n / 100)`, and the maximum is the largest sample. Nothing is interpolated.

### Results

The runs were at commit `d3eb21fe`, 2026-12-16 06:52–06:59 UTC. The host was a MacBookPro18,3 (Apple M1 Pro, 8 performance and 2 efficiency cores, 16 GiB) on macOS 26.7.3, with `rustc 1.96.0` in the release profile. It ran on AC power with low-power mode off and no thermal warning, and nothing else was compiling. It was not idle: load averages were 2.6 to 3.8. Each run took 500 pairs per comparison after 20 warmup pairs. Each cell below is the lowest and highest value of that percentile across the five runs, in milliseconds. The per-run values, the environment and the calibration are in the [evidence record](../../audits/pr-landing-evidence/316/README.md).

| Operation | Size | Path | Clock | p50 | p90 | p99 | Maximum |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Read-to-write | 1 MiB | Pipeline | Elapsed | 5.97–6.22 | 6.00–6.33 | 6.17–6.61 | 6.39–9.43 |
| Read-to-write | 1 MiB | Copy loop | Elapsed | 6.07–6.29 | 6.12–6.38 | 6.28–6.98 | 6.53–15.70 |
| Read-to-write | 1 MiB | Pipeline | Process CPU | 5.97–6.22 | 6.00–6.30 | 6.17–6.46 | 6.38–6.75 |
| Read-to-write | 1 MiB | Copy loop | Process CPU | 6.07–6.29 | 6.12–6.38 | 6.26–6.56 | 6.51–8.88 |
| Read-to-write | 4 MiB | Pipeline | Elapsed | 23.91–24.81 | 24.03–25.24 | 24.63–26.19 | 25.57–47.81 |
| Read-to-write | 4 MiB | Copy loop | Elapsed | 24.45–25.14 | 24.53–25.58 | 24.92–26.48 | 26.67–40.35 |
| Read-to-write | 4 MiB | Pipeline | Process CPU | 23.91–24.72 | 24.03–25.13 | 24.63–25.83 | 25.58–32.84 |
| Read-to-write | 4 MiB | Copy loop | Process CPU | 24.45–25.04 | 24.53–25.44 | 24.92–26.23 | 26.30–30.53 |
| Copy-to-write | 1 MiB | Pipeline | Elapsed | 7.35–7.73 | 7.38–7.96 | 7.60–9.11 | 7.66–18.52 |
| Copy-to-write | 1 MiB | Copy loop | Elapsed | 12.17–12.73 | 12.22–13.08 | 12.55–14.32 | 12.61–31.54 |
| Copy-to-write | 1 MiB | Pipeline | Process CPU | 7.36–7.71 | 7.39–7.91 | 7.59–8.34 | 7.66–14.90 |
| Copy-to-write | 1 MiB | Copy loop | Process CPU | 12.17–12.71 | 12.22–12.98 | 12.50–13.58 | 12.61–18.40 |
| Copy-to-write | 4 MiB | Pipeline | Elapsed | 29.45–30.35 | 30.64–30.94 | 31.20–33.20 | 31.91–53.04 |
| Copy-to-write | 4 MiB | Copy loop | Elapsed | 48.80–50.09 | 50.59–51.20 | 51.25–53.23 | 52.48–82.79 |
| Copy-to-write | 4 MiB | Pipeline | Process CPU | 29.45–30.33 | 30.58–30.92 | 31.17–31.69 | 31.33–42.50 |
| Copy-to-write | 4 MiB | Copy loop | Process CPU | 48.80–50.07 | 50.50–51.14 | 51.23–52.38 | 52.01–61.24 |

### Reading

The reading applies one rule: no regression is reported when every p50, p90 and p99 of the pipeline is at or below the same-run baseline in every run, on both clocks. No tolerance is declared, although Testing Standards §16 asks for one. The owner accepts this as an explicit gap: a tolerance is to be set prospectively, before a future benchmark meant to adjudicate regressions, and none was selected after seeing these results. By that rule, no regression was observed. Read-to-write's p50 was 0.9% to 2.2% lower. Copy-to-write's p50 was 39.3% to 39.7% lower. The maxima are noisy on both paths, with single spikes of up to 83 ms. In runs 3 and 4 the pipeline's read-to-write maximum was the higher of the two. Elapsed and process CPU agree closely, as expected for a single thread. These figures describe this host and commit. They are not a claimed property of the pipeline.

The calibration ran single runs of a build in which `WriteSink::apply` hashes part of every segment again. When it hashes a quarter of each segment, the harness reports the pipeline's read-to-write p50, p90 and p99 above the copy loop at both sizes. They are 3.1% to 6.3% above in elapsed time (against 0.8% to 1.6% below in the unchanged build), and 3.1% to 5.5% above in process CPU time (against 0.7% to 1.6% below). When it hashes a sixteenth, the result is mixed. So differences of a few percent are resolved on this host, and read-to-write's 1–2% is near the edge of that resolution. Copy-to-write's gap is far outside it. The gap is on the copy loop's side. Staging from its buffer costs about as much again as reconstructing the buffer: about 12.4 ms in all, against about 6.1 ms to reconstruct and write. Why that staging costs more than the pipeline's staging through its verifying reader was not investigated. The earlier divan figure for that copy loop, 7.90 ms at 1 MiB on the closed #107 branch (`1dbbf7f`, 2026-09-30), does not reproduce: the same commit measures 12.33 ms on this host. Why the September run recorded 7.90 ms was not determined; its host and conditions were not recorded.

Not measured: hosts other than this one, sizes other than 1 MiB and 4 MiB, and confidence intervals. The five original raw sample files are committed under the evidence record and verified against their recorded SHA-256 digests. A law in `keep-benchmark` pins their BLAKE3 digests, so any byte change fails it. `keep-transfer-pipeline-samples summarize` recomputes `summary-all.tsv` from them byte for byte, and a second law checks that on every test run. The harness binary links `allocation-counter`'s counting global allocator, as every `keep-benchmark` binary does. Divan, which does not link it, agrees with the harness within about 4%. The benchmark and the sampling harness stay, so a later change can be compared against the copy loop.

## Still owed

- A profile mismatch between stores cannot be exercised while one storage
  profile is registered; the destination's own chunking decides its
  layout, so the copy receipt's layout may differ from the source's.
- Copy into a durable destination waits for durable ingestion (#82).
- The Worldline copy through the pipeline is owed with the durable
  Worldline run (#126).
- Multi-threaded pipelines stay out of scope until a bounded-memory proof
  exists.
