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
  [Allocation does not grow with the
  blob](#allocation-does-not-grow-with-the-blob) gives the measurements
  and the bounds' derivation.
- `benches/transfer_pipeline.rs` (`cargo bench --bench transfer_pipeline`)
  times read-to-write and copy-to-write through the pipeline against the
  caller-owned copy loop at 1 MiB and 4 MiB. [The CPU
  criterion](#the-cpu-criterion-not-demonstrated-and-not-pursued) records
  what it measured.

## Allocation does not grow with the blob

Transient allocation is an operation's peak allocation minus what is still
held when it returns: what the operation needed in passing. Retained
allocation is what is still held when it returns. A `ReferenceStore`
destination keeps the whole blob in memory, so the retained bytes grow with
the blob by design. The pipeline's claim has two parts: the transient does
not grow with the blob, and nothing is retained beyond the blob and the
destination's bookkeeping for it. The second part is needed because the
transient is a difference: memory a pipeline kept would be subtracted out
of it.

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

**The transient bound.** Copy-to-write's transient is the destination's
scratch for one chunk: a chunk is at most `FastCdc::MAXIMUM_CHUNK_LENGTH`,
262,144 bytes, and the measurements sit just under that at every size. The
law's bound is one and a half maximum chunks, 393,216 bytes: half a chunk
above the measurement, and below the 521,700 bytes of a pipeline that holds
one more maximum chunk while staging.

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

## The CPU criterion: not demonstrated and not pursued

The task's acceptance asked for a benchmark showing lower CPU and lower
allocation than a caller-owned copy loop. Lower allocation is shown above.
Lower CPU is not, and I do not claim it.

What was measured: on the closed #107 branch (`1dbbf7f`; 2026-09-30, divan,
100 samples, authoring machine; not re-measured since), read-to-write
medians were 5.96 ms against 6.54 ms at 1 MiB and 26.33 ms against 26.66 ms
at 4 MiB; copy-to-write medians were 7.74 ms against 7.90 ms at 1 MiB and
32.38 ms against 31.76 ms at 4 MiB. The differences are within the run's
noise, and at 4 MiB copy-to-write the pipeline was the slower of the two.
Both paths authenticate every byte; the pipeline removes a buffer, not
that work.

The criterion is therefore amended to "no worse than noise on CPU; less
allocation, independent of blob size". That resolution is recorded on the
task in [flyingrobots/keep#72
(comment)](https://github.com/flyingrobots/keep/issues/72#issuecomment-7440963966).
The size-independent allocation
bounds are the evidence for the pipeline's benefit. The benchmark stays so
that a later change can be compared against the copy loop.

## Still owed

- A profile mismatch between stores cannot be exercised while one storage
  profile is registered; the destination's own chunking decides its
  layout, so the copy receipt's layout may differ from the source's.
- Copy into a durable destination waits for durable ingestion (#82).
- The Worldline copy through the pipeline is owed with the durable
  Worldline run (#126).
- Multi-threaded pipelines stay out of scope until a bounded-memory proof
  exists.
