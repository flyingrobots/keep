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
//! - how many times the read flushed the output: both adapters document
//!   that a read does not flush the caller's writer;
//! - whether the read returned a receipt or refused;
//! - the receipt fields both adapters promise: target, exact layout
//!   identity, requested range (range reads) and emitted length;
//! - the refusal, as a typed class with its contractual payload: an absent
//!   blob and the blob named; an absent layout and the layout named; a range
//!   beyond its target, with the range and the target length; an output that
//!   stalled or failed, with the layout, the accepted length and, for a
//!   failure, the kind of the caller's own error.
//!
//! Every history asks each of the five methods about every stored content,
//! every absent content, and both near-miss forms of every stored content
//! (the same digest claiming a longer length; the same length under another
//! digest), so a fault that touches one content or one method is not left
//! to a draw.
//!
//! Before a history starts, the identities in the reference store's commit
//! receipts are required equal to the identities the durable test builder
//! derives for the same contents. That check has no durable store on its
//! right-hand side: no durable writer returns a commit receipt yet (#82).
//! The durable snapshot itself is then required to hold every stored content
//! and reconstruct it to its source bytes under a receipt naming those
//! identities, and to hold no absent one, before the first step runs. After
//! the history, the same holds on both adapters.
//!
//! # What is excluded, and why
//!
//! Not compared:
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
//! Not generated, so not exercised:
//!
//! - A range whose end overflows: `ByteRange::new` refuses it at
//!   construction, so it never reaches either store.
//! - An identity that is not canonical text: parsing refuses it before a
//!   store sees it. This includes a layout identity whose length is not a
//!   whole number of entries, so the longer-length layout near miss claims
//!   one more entry, not one more byte.
//! - An output that is interrupted, accepts bytes in a fixed partition, or
//!   reports more bytes than it was given: the per-adapter output laws cover
//!   those; here an output accepts everything, stalls, fails a write, or
//!   fails a flush.
//! - Any error a history cannot provoke over an intact store (corruption, a
//!   missing chunk, a view that cannot be re-admitted, a membership
//!   failure). These are not skipped if they occur: an error outside the
//!   shared classes is reported as unclassified and fails the law, even
//!   when both adapters return it.
//!
//! # What this law cannot see
//!
//! - Writes. The durable adapter has no staging writer (#82), so the two
//!   stores are populated by different means and only reads are
//!   differential; write histories are #274. A divergence can come from the
//!   durable builder in `tests/support/populated_store.rs`, and the report
//!   says so.
//! - Durable behaviour with no in-memory equivalent: opening, fencing,
//!   namespace admission, recovery, and content that is catalogued but not
//!   retained. Each has its own contract.
//! - A blob with more than one committed layout: one storage profile is
//!   registered, so every content has exactly one.
//! - A shared misreading. Both adapters use the same domain read cores and
//!   the same identity derivation, so an error common to both passes the
//!   differential; the specified examples, the final-state assertions and
//!   the per-adapter laws with independent oracles guard that.
//!
//! # What is sampled
//!
//! Identities are enumerated for whole reads into an unbounded output only.
//! Which content a partial range, an out-of-bounds range or a bounded
//! output is drawn against, and where inside it, is sampled by the seed;
//! so is the digest digit of the further near misses. Of 384 steps, 144
//! name an identity no adapter holds and end in an absence answer, and 26
//! successful range reads are of empty ranges.
//!
//! # Sizes and bounds
//!
//! The generator, reducer and fault-detection laws are small. The agreement
//! laws and the specified examples are medium: each builds one durable store
//! in an owned scratch directory, on Linux and macOS only. No network,
//! clock, sleep, thread or ambient randomness. The shared sandbox reads
//! `KEEP_TEST_SCRATCH_ROOT` to place its directory and the process id to
//! name it; neither enters generation or a verdict. Bounds: three recorded
//! seeds; 384 steps per history; at most 256 KiB per content and under
//! 2 MiB per content set; two outputs of one operation held at a time; at
//! most 8192 operations replayed by one reduction. No time or memory
//! ceiling is enforced by a runner.
//!
//! Delete when a published adapter conformance suite (#272) or the write
//! histories of #274 subsume these laws.

#[path = "differential_read_histories/suite.rs"]
mod suite;
