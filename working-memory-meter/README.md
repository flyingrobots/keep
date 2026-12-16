# working-memory-meter

A dev-only instrument that reports an operation's heap working memory separately from the bytes it retains. It is not a Keep product crate: no Keep storage, identity, format or durability code depends on it, and it is never published.

## What it measures

Every figure is in requested bytes (`Layout::size`), recorded on the thread that calls `measure`, while the measured operation runs.

- **Working memory** at a moment is the total size of the blocks the operation allocated that are live at that moment and freed before the operation returns.
- **Working high water** is the maximum working memory over the operation, with the event at which it was first reached and the largest transient blocks live there (`composition`, at most eight).
- **Retained** is the total size of the blocks the operation allocated that are still live when it returns.
- **Live high water** is the maximum bytes live at once among blocks the operation allocated, transient and retained together. For a workload that frees no block allocated before the measurement, it equals `allocation-counter`'s `bytes_max`.
- **Preexisting freed** is the total size of blocks that existed before the operation and that it freed. These frees are never credited against working memory or live bytes. A block that existed before the operation and that the operation reallocates counts its old size as preexisting freed and its whole new size as a block the operation allocated: retained if it is still live at return, working memory if it is freed before then. The meter cannot tell that the new block continues the old one.
- **Phase rows** split the operation at `PhaseMarker::begin` calls. Each row has its label, first event, working high water while it was current and the retained bytes allocated in it. The rows' retained bytes sum to the total, and the largest row high water is the operation's.

A block freed before the peak and a block overlapping the peak both count in full while live, and retained blocks are never subtracted from the transient. Those are the two blind spots of the peak-minus-retained metric this meter replaces (#422, #423).

## Invariants

The crate is Keep's second unsafe boundary. `rationale.md` records why. Each `unsafe` block relies on these invariants, and each carries a `SAFETY:` comment that names the ones it uses.

1. **Forwarding.** `MeteredAllocator` passes every `GlobalAlloc` call to `System` with its arguments unchanged and returns `System`'s result unchanged. The `GlobalAlloc` contract is therefore `System`'s.
2. **Non-allocating hot path.** Recording reads a const-initialized thread-local `bool` that has no destructor, does one atomic increment, and when in bounds writes five atomic words into a preallocated slot. It never allocates, locks, panics, unwinds or calls user code, so it cannot re-enter the allocator.
3. **Publication lifetime.** The log's base pointer and capacity are published from a live `&[Slot]` by a `Publication` that borrows it, and unpublished (base null, recording off) when the `Publication` drops, including on unwind. A write through the base pointer is in bounds (`index < capacity`) and inside a live allocation.
4. **Single writer.** Only a thread whose recording flag is set writes slots. Only the measuring thread sets its flag, and a process-wide lock admits one measurement at a time, so each slot has one writer. The slot words are atomic, so even a broken invariant would not be a data race.
5. **Refuse, never approximate.** An operation that records more events than the log holds refuses with `MeterRefusal::LogCapacityExceeded`. A nested measurement on one thread refuses with `NestedMeasurement`. A free whose size differs from the allocation's refuses with `InconsistentFree`. An address reused while the log still holds it live, which means a block was freed on an unrecorded thread, refuses with `UnrecordedFree`. Byte arithmetic is checked and refuses with `ByteCountOverflow`.
6. **Allocator-independent reallocation.** A reallocation is analysed as allocating the new block and then freeing the old one, even when the allocator grows in place. Figures are therefore the same on macOS and Linux. `allocation-counter` 0.8.1 inherits the same order from `GlobalAlloc::realloc`'s default.

## Using it

Add the crate as a dev-dependency and call `measure` from a test:

```rust
use working_memory_meter::{EventCapacity, PhaseLabel, measure};

let measured = measure(EventCapacity::new(1 << 20)?, PhaseLabel::new("stage"), |phases| {
    let staged = stage();
    phases.begin(PhaseLabel::new("commit"));
    commit(staged)
})?;
let report = measured.report();
```

Linking the crate installs its global allocator. A binary has only one, so a test binary that names this crate cannot also name `allocation-counter`: the compiler refuses the pair. Put meter laws and `allocation-counter` laws in separate test binaries.

The event log is allocated before recording and freed after it, so it never appears in a report. Size the capacity at about twice the operation's allocation count: one event per allocation, free or reallocation, plus one per phase marker. One event takes 40 bytes on a 64-bit target, and `EventCapacity::MAXIMUM` (4,194,304 events) is a 160 MiB log. Analysis after recording allocates in proportion to the events recorded.

## Limits

- Only the measuring thread is recorded. Memory a helper thread allocates is invisible. A block the operation allocates and another thread frees looks retained, unless its address is reused, which refuses.
- Figures are requested sizes. Allocator rounding, fragmentation and the stack are not measured.
- Measurements serialize process-wide: a measurement on another thread waits for the current one.
- The laws in `tests/` and the unit laws in `src/` are calibration evidence for this instrument. They establish nothing about Keep storage. The workspace forbids `unsafe_code`, so the compiler refuses unsafe code in every crate that inherits the workspace lints. This crate and `repository-process-spawn` instead carry a copy of the workspace lint tables that allows it. `xtask/tests/unsafe_admission_contract.rs` checks that only those two crates leave the workspace lints. It takes the members from `cargo metadata`, so the check includes members that are not listed in the root manifest and that their copies match. It also uses `cargo metadata` to check that no package depends on this crate except as a dev-dependency.
