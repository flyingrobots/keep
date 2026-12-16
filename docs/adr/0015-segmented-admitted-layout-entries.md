# ADR-0015: Segmented Admitted Layout Entries

- Status: Proposed (accepted on merge)
- Date: 2026-12-16
- Owners: Keep layout semantics and the public `AdmittedLayout` API
- Related issue: [#446](https://github.com/flyingrobots/keep/issues/446) (this record and the additive view), [#448](https://github.com/flyingrobots/keep/issues/448) (removal of the contiguous accessor), and the size-independent working-memory requirement of [#422](https://github.com/flyingrobots/keep/issues/422) and [#423](https://github.com/flyingrobots/keep/issues/423)
- Depends on: [ADR-0013](0013-canonical-layout-format-layer.md) (the canonical layout format layer, which this record leaves unchanged)

This record decides that consumers of an admitted layout must not depend on its entries being one contiguous slice. It adds a storage-agnostic view, `LayoutEntries<'_>`, and records that `AdmittedLayout::entries() -> &[LayoutEntry]` is removed. The view and the migration of every in-repository caller land with #446; the removal lands with #448, which carries a `BREAKING CHANGE` footer and may merge only after this record has merged.

## Context

`AdmittedLayout` holds its entries as `Box<[LayoutEntry]>` (`src/layout/admitted.rs`), and `entries()` returns that storage as `&[LayoutEntry]`. The signature makes contiguity part of the public API: any caller may index, slice, pattern-match or pass the slice to a function that takes `&[LayoutEntry]`.

Issue #422 requires that the transient working memory of ingest and copy-to-write be independent of the blob's length and of its chunk count. Ingest and copy admit a layout from a one-pass `Read` whose length is unknown until the stream ends. The design for #422 measured the cost of building a contiguous entry array from that stream: the span vector and the final entry array are live together, and the span vector's geometric growth briefly holds its old and new buffers as well. At 16,384 chunks that is 917,504 bytes of spans on top of 786,432 bytes of entries, all of it proportional to the chunk count.

### The impossibility argument

If a layout's retained entries live in one contiguous allocation and they come from a one-pass stream of unknown length, the proportional transient cannot be removed:

1. The final allocation of `48 × N` bytes can only be requested once `N` is known, which is when the stream ends.
2. By then the stream is consumed. Entries `0..N−1` cannot be recomputed from the input, and the chunk set cannot recover their order, so they must already be live somewhere else when the final buffer is allocated.
3. That second copy is at least about `36 × (N − 1)` bytes (an offset is derivable from the preceding lengths, the chunk identity and length are not), so transient memory grows with `N`.

The ways around step 1 each break another contract; they are listed under [Alternatives considered](#alternatives-considered). Storing entries in fixed-size blocks that are never copied once full removes step 2: each entry is written once, into the storage it is retained in. Block storage cannot honour `entries() -> &[LayoutEntry]`, so the accessor has to go.

### What the accessor is used for

Before this record, 22 call sites in the library and its unit tests, 9 in integration tests, and 6 in the benchmark crate called `entries()`. Every one needed only length, indexed access, forward or reverse iteration, a sub-range of iteration, or (in range planning) a search for the entry holding a byte offset. None needed the entries to be adjacent in memory.

## Decision

1. **A storage-agnostic view.** `keep::LayoutEntries<'layout>` is a `Copy` view of one admitted layout's canonical ordered entries, returned by the additive `AdmittedLayout::entry_view()`. It offers:
   - `len()` and `is_empty()`;
   - `get(index) -> Option<LayoutEntry>`, by value, `None` for every `index >= len()`;
   - `iter() -> LayoutEntriesIter<'layout>`, which yields entries by value in canonical order and implements `ExactSizeIterator`, `DoubleEndedIterator` and `FusedIterator`, with `nth` and `nth_back` forwarded so skipping is not a linear walk;
   - `partition_point_by_offset(predicate)`, the binary search range planning needs: it returns the number of leading entries whose offset satisfies a predicate that partitions the strictly increasing offsets;
   - `IntoIterator` for the view and for a reference to it.

   No operation performs I/O or allocates. The view exposes no slice, so #448 can change its representation to blocks without changing any consumer.
2. **Migrate every in-repository consumer now.** #446 moves every call site to the view: authenticated reads (`chunk_reader.rs`, `reconstruction.rs`, `range_read_execution.rs`), profile replay (`profile/verification.rs`), blob and closure verification, the reference store's publication checks, the layout record encoder, range planning, the benchmark crate, and the tests. Range planning now finds its interval with two calls to `partition_point_by_offset` (`O(log n)` entries inspected instead of a linear scan).
3. **Deprecate, then remove.** `entries()` stays in #446 so the change is additive and both accessors agree, but it is `#[deprecated]`. The workspace denies warnings in CI (`cargo clippy -D warnings`), so any new or in-flight use outside an explicit `#[expect(deprecated)]` fails the gate. The only such use is the law `entry_view_agrees_with_the_entry_slice` in `tests/layout_entry_view.rs`, which uses the slice as its oracle. #448 removes `entries()`, changes the storage to fixed-size blocks, deletes that oracle use, and carries a `BREAKING CHANGE` footer.

### What does not change

- **Identity.** `LayoutId`, its preimage and its derivation (ADR-0002, ADR-0013) are untouched. The layout record encoder emits the same bytes in the same order; only the way it walks the entries changes.
- **Canonical encoding.** The canonical layout record format, its fixtures and its decoder are untouched.
- **Verification.** Blob, closure and profile verification visit the same entries in the same order and refuse with the same typed errors.
- **Refusals.** Every admission refusal is unchanged; `from_spans` and `decode_record` are untouched. For every admitted layout, `plan_range` returns the same plan and the same `OutOfBounds` refusal as before. Its other variants (`EntryEndOverflow`, `EntryIndexOverflow`, `NoOverlap`, `EntryIntervalInverted`) were unreachable for an admitted layout, because admission proves the entries tile the target from offset zero with representable ends; they remain in the public enum, and the binary search keeps defensive checks that refuse with `EntryEndOverflow`, `NoOverlap` or `EntryIntervalInverted` rather than trust that proof. `EntryIndexOverflow` is no longer produced. Range reads keep `PlanEntriesUnavailable` with the same fields.
- **Admissible inputs.** The same layouts are admitted and the same are refused.

### Why this is engineering, not an owner escalation

The coordinator ruled on 2026-12-16, under the owner's standing engineering delegation, that replacing `AdmittedLayout::entries() -> &[LayoutEntry]` is an engineering decision that needs this record and a `BREAKING CHANGE` footer on #448, not an owner escalation. The ruling rests on four facts:

- Keep is `version = "0.0.0"` with `publish = false` (`Cargo.toml`); there is no released public API to break.
- No other flyingrobots repository uses `AdmittedLayout` (GitHub code search for `AdmittedLayout` across the `flyingrobots` owner returns only `flyingrobots/keep`).
- No ADR commits to the slice signature. ADR-0013 governs where layout identity is derived and the canonical record; it does not mention `entries()`.
- No guarantee changes: identity, canonical encoding, verification, refusal semantics and admissible inputs are as listed above.

The change is required, not optional: without it the size-independent transient-memory requirement of #422 cannot be met for one-pass ingest (see [the impossibility argument](#the-impossibility-argument)).

## Alternatives considered

- **Reserve capacity for the entry limit up front.** A single allocation of `48 × entry_limit` bytes never needs a second copy. Rejected: retained metadata would become `48 × limit` for every layout, about 50 MB at `LayoutEntryLimit::MAXIMUM` for a one-chunk blob, which violates the retained-allocation contract and the retained law of #316.
- **Rely on `realloc` growing in place.** Rejected: the allocator does not guarantee it. The design for #422 measured the same 16,384-chunk ingest at 1,179,649 bytes of working memory when growth happened in place and 1,638,984 bytes when the block moved. A bound that holds only on some allocators and heap states is not a bound.
- **Add a size hint to the ingest port.** If callers declared the chunk count in advance, the array could be allocated once. Rejected: the chunk count is a function of the content-defined chunker over bytes not yet read, so no caller can know it, and a wrong hint would either reintroduce the copy or need a refusal path for honest callers.
- **Change `entries()` in place to return `LayoutEntries<'_>`.** Rejected for the intermediate state: it would break every caller in one step with no point at which both accessors exist and agree. A new name lets #446 be additive and lets a property test pin the agreement before #448 removes the old accessor.
- **Keep `entries()` by materializing a contiguous copy on demand.** Rejected: it hides an allocation proportional to `N` behind an accessor that reads as free, which Keep's performance rules forbid ("APIs that materialize full content must say so explicitly"), and callers would pay it on every read path.

## Migration

For code outside this repository that uses `AdmittedLayout` (for example through the `adapter-conformance` feature):

| Before | After |
| --- | --- |
| `layout.entries().len()` | `layout.entry_view().len()` |
| `layout.entries().is_empty()` | `layout.entry_view().is_empty()` |
| `layout.entries().first()` | `layout.entry_view().get(0)` |
| `layout.entries().last()` | `layout.entry_view().iter().next_back()` |
| `layout.entries().get(i)` (a reference) | `layout.entry_view().get(i)` (a value) |
| `layout.entries().iter().copied()` | `layout.entry_view().iter()` |
| `for entry in layout.entries()` | `for entry in layout.entry_view()` |
| `layout.entries().get(a..b)` | check `b <= len` and `a <= b`, then `iter().skip(a).take(b - a)` |
| `entries.partition_point(\|e\| p(e.offset()))` | `entries.partition_point_by_offset(p)` |
| anything needing `&[LayoutEntry]` | `iter().collect::<Vec<_>>()`, an explicit allocation |

`entry_view()` and `entries()` coexist until #448. During that window `entries()` warns as deprecated.

## Consequences

- Consumers no longer depend on how entries are stored, so #448 can make storage segmented without touching them, and ingest can admit entries one at a time into their retained storage.
- Range planning inspects `O(log n)` entries instead of scanning up to the requested range.
- The view yields entries by value. `LayoutEntry` is `Copy` and 48 bytes, so no caller needed a reference, but a caller cannot hold `&LayoutEntry` borrowed from the layout.
- Callers lose slice-only operations (`windows`, `chunks`, slice patterns, `binary_search_by`). Any future need for one is either a new view method that a block store can implement, or an explicit collection into a `Vec`.
- Code in flight that still calls `entries()` fails clippy after this lands and must migrate before it merges.
- Removing `entries()` in #448 is a breaking change to the public API and is marked with a `BREAKING CHANGE` footer.
