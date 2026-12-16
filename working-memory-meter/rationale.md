# Admitting a GlobalAlloc wrapper as Keep's second unsafe boundary

Status: accepted for #443. Governs: Keep's unsafe-code policy (`docs/Rust Standards.md`, unsafe admissions) and the measurement evidence behind Keep's transient-allocation laws (#422, #423).

## Decision

Keep admits a second dedicated unsafe crate, `working-memory-meter`, beside `repository-process-spawn`. It is a dev-only workspace member that no product code depends on. Its only unsafe code is an `unsafe impl GlobalAlloc` that forwards to `System` and records `(address, size, kind)` events into a preallocated log, and one pointer offset into that log. `README.md` beside this file states the invariants those blocks rely on. The crate denies `unsafe_op_in_unsafe_fn`, carries an explained crate-level `unsafe_code` allowance, and holds no storage, identity, format or application policy.

## Why unsafe is necessary

Working memory, as #422 defines it, needs to know which blocks the operation freed before returning and how many bytes they held while live. That needs per-block identity: the address of each allocation and of each free. Rust observes heap events only through the global allocator, and `GlobalAlloc` is an `unsafe trait`. No safe interface reports frees.

The measurement shows the safe alternative is wrong, not just slower. Keep's laws used `allocation-counter`, whose running counter reports peak minus retained. In the #422 design probe at `56db0407`, a release build on macOS arm64, that metric read the 1 GiB reference-to-reference copy as 628,136 B. This meter's prototype read it as 2,320,288 B of working memory. A whole-blob buffer freed before `copy_layout` read about 260 K under the old metric at both 1 MiB and 16 MiB, and 1,048,576 and 16,777,216 B under this meter. The old metric cannot see that pattern, so no safe arrangement of it can prove the transient law.

## Alternatives rejected

- **Keep `allocation-counter` and subtract retained bytes.** This is the metric being replaced. It misses a buffer freed before the peak, and it subtracts retained entries from the transient.
- **Patch or fork `allocation-counter`.** It is also an unsafe `GlobalAlloc`, so moving the unsafe code to a vendored copy does not remove it. It also records no addresses, so survival cannot be computed. Writing the wrapper here keeps the unsafe code reviewable in the repository.
- **Record into a growable `Vec` from the allocator.** Growing the log would re-enter the allocator from inside the allocator. The log is allocated before recording and refuses on overflow instead.
- **Model `realloc` as the allocator really behaved.** In-place growth made the prototype's figures host-dependent: 1,179,649 versus 1,638,984 B at 16,384 chunks. Alloc-then-free is deterministic and conservative, and it matches `allocation-counter`'s inherited default.
- **A `static mut` array as the log, as in the prototype.** A fixed static size wastes memory in every test binary and needs `unsafe` for every access. Atomic slots in a caller-sized buffer need one bounded pointer offset.
- **A product-crate feature.** An unsafe global allocator inside `keep` would put unsafe code in the product crate and replace the allocator of every binary that enables the feature.

## Consequences

A test binary that names this crate cannot also name `allocation-counter`; the compiler refuses the pair. The existing laws in `tests/transfer_pipeline_allocation_bound.rs` and `tests/streaming_cdc_memory.rs` keep using `allocation-counter` until #422 and #423 move the laws that need working memory. This crate's own laws are calibration evidence and establish nothing about Keep storage. Miri does not run in CI, so the unsafe blocks have no Miri evidence: they are covered by review, the stated invariants and the crate's calibration laws.
