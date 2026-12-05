//! One generated read history, applied to the reference store and to a
//! durable snapshot that hold the same contents, shows a caller nothing that
//! tells the two adapters apart.
//!
//! Neither adapter is the oracle. A disagreement is a finding about the
//! pair: the law reports both observations, the first divergent step by
//! index, and a reduced history that still reproduces. Do not make the law
//! pass by excluding the observation that differs.
//!
//! # What is compared
//!
//! For every step, through `ContentReads` alone:
//!
//! - the membership answer of `contains_blob`;
//! - every byte the output accepted, on success and on refusal;
//! - whether the read returned a receipt or refused;
//! - the receipt fields both adapters promise: target, exact layout
//!   identity, requested range (range reads) and emitted length;
//! - the refusal, as a typed class with its contractual payload: an absent
//!   blob and the blob named; an absent layout and the layout named; a range
//!   beyond its target, with the range and the target length; an output that
//!   stalled or failed, with the layout, the accepted length and, for a
//!   failure, the kind of the caller's own error.
//!
//! Before a history starts, the blob and layout identities the two adapters
//! report for each content are required equal. After it, every stored
//! content must still be present and reconstruct to its source bytes on
//! both, and every absent one must still be absent.
//!
//! # What is not compared, and why
//!
//! - `DurableView` on durable receipts (catalog generation, catalog digest,
//!   retention head): physical evidence of the pinned view with no in-memory
//!   equivalent. The durable read laws own it.
//! - The error types themselves, their `Display` text and the shape of
//!   their `source()` chain: the durable adapter boxes the domain errors by
//!   design. The classes and payloads above are what a caller can act on.
//! - The message and inner value of an output error: they are the caller's
//!   own; only its kind is compared.
//! - How an adapter partitions its `write` calls: the contract is the
//!   accepted prefix, which the generated sinks measure independently of
//!   call sizes.
//! - Time, allocation and I/O counts: not observed by a caller of the port.
//!
//! Nothing else is excluded. An error outside the shared vocabulary
//! (corruption, a missing chunk, a view that cannot be re-admitted, any
//! membership failure) is not skipped: it is reported as unclassified and
//! fails the law, even when both adapters return it.
//!
//! # What this law cannot see
//!
//! - Writes. The durable adapter has no staging writer (#82), so the two
//!   stores are populated by different means and only reads are
//!   differential; write histories are #274. A divergence can come from the
//!   durable builder in `tests/support/populated_store.rs`.
//! - Durable behaviour with no in-memory equivalent: opening, fencing,
//!   namespace admission, recovery, and content that is catalogued but not
//!   retained. Each has its own contract.
//! - A blob with more than one committed layout: one storage profile is
//!   registered, so every content has exactly one.
//! - A shared misreading. Both adapters use the same domain read cores and
//!   the same identity derivation, so an error common to both passes here;
//!   the specified examples and the per-adapter laws with independent
//!   oracles guard that.
//!
//! # Sizes and bounds
//!
//! The generator, reducer and fault-detection laws are small. The agreement
//! law and the specified examples are medium: each builds one durable store
//! per seed in an owned scratch directory, on Linux and macOS only. No
//! network, clock, sleep, thread or ambient randomness. Bounds: four
//! recorded seeds; 384 steps per history; at most 256 KiB per content and
//! under 2 MiB per content set; two outputs of one operation held at a
//! time; at most 8192 operations replayed by one reduction. No time or
//! memory ceiling is enforced by a runner.
//!
//! Delete when a published adapter conformance suite (#272) or the write
//! histories of #274 subsume these laws.

#[path = "differential_read_histories/suite.rs"]
mod suite;
