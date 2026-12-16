# Reference adapter internal decisions

## Chunk and blob indexes are balanced trees of boxed nodes

`ReferenceStore` keeps its committed chunks in `ReferenceChunkIndex` (`chunk_index.rs`) and its (blob, layout) pairs in `BlobLayoutIndex` (`blob_layout_index.rs`). Both are built on `OrderedNodeTree` (`ordered_node_tree.rs`): an AVL tree, in safe Rust, whose entries each live in their own heap node.

Staging builds its set of new unique chunks from the same nodes, one allocation per new chunk, which the staged work retains anyway. `publish` validates exactly as before, then moves each staged node into the store's index. A node whose identity the store already holds is dropped instead: validation has already compared its bytes with the held bytes and refused `PublishError::ConflictingChunk` on a difference, so dropping it only frees memory. Moving a node allocates nothing, so commit never holds a second copy of the per-unique-chunk index (inventory item I7 of the #422 working-memory audit). Commit allocates a constant 1,808 bytes at 221, 893 and 3,561 unique chunks (`tests/reference_commit_memory.rs`); before #449 it allocated 24,280, 91,224 and 356,472 bytes.

Refusal and atomicity are unchanged. Every check runs against the unchanged store before `publish` mutates anything; the staged nodes move only after validation succeeds; an abandoned `StagedBlob` drops its own nodes without touching the store. Commit into another store, deduplication against already-stored chunks and capacity accounting are unchanged: capacity is still charged only for staged chunks the destination lacks, as `validate_pending_chunks` computes.

### Lookup cost

An AVL tree of N nodes is at most 1.4405 · log2(N + 2) − 0.3277 high, so every chunk lookup (staging, deduplication, validation, commit insertion, reads) visits at most that many nodes. `lookup_cost_law_tests.rs` counts the visits and holds every descent to 3/2 · ceil(log2(N + 1)) after each of 10,000 one-chunk commits, so the bound depends on N alone, not on how many commits produced the chunks.

The misindex refusal (`PublishError::CommittedLayoutMisindexed`) needs a blob other than the expected one that names a layout. Before #459 `first_other_index` scanned every blob on every commit, which made a long sequence of commits quadratic. `BlobLayoutIndex` keeps the pairs in two trees, one keyed (blob, layout) and one keyed (layout, blob), so that lookup is at most two descents, held to 3 · ceil(log2(B + 1)) visits for B blobs. Both trees change only together, through the index's own insert and (test-only) remove.

Insertion recurses once per level, so its depth is the tree height. In-order traversal recurses the same way. Dismantling the tree, in `Drop` and when commit moves nodes out of the staged set, is iterative: it rotates the root's left spine away one node at a time, so it takes O(N) steps, allocates nothing and uses constant stack (`an_index_of_200_000_chunks_drops_without_exhausting_the_stack`).

### Measured cost

Retained bytes per one-chunk commit, `tests/reference_commit_retention.rs`, 10,000 commits, same harness, debug and release: `main` before #449 retained 899 bytes; the interim #449 generation chain retained 1,436; this tree retains 546. A chunk node is 72 bytes (identity, byte pointer, two child pointers and a height), against an amortized share of a `BTreeMap` leaf on `main`; the blob index costs two 88-byte nodes per pair, against a map entry and a single-element `BTreeSet` leaf on `main`.

Time, release benchmark `benches/reference_commits.rs` (100,000 distinct one-chunk commits into one store), run against `main` (`56db0407`) in the same session on one Apple M1 Pro, two alternating runs (main first): `main` took 2.059 min and 2.568 min, this tree 446.5 ms and 453.3 ms. `main` scans every blob on each commit, so its time grows quadratically with the commit count; which part of `main`'s time that scan accounts for was not profiled. The review of the interim chain measured `main` at 134 s and the chain at 542 s for the same workload.

### Rejected

- **A generation chain of adopted staged maps** (the interim #449 design). Adoption was allocation-free, but each generation added a mostly empty map node and every newly staged chunk walked all G generations: lookups cost O(G log n), the review measured the 100,000-commit workload 4 times slower than `main` and retained 59% more per commit.
- **Merge the staged map into one store `BTreeMap`.** `BTreeMap::append` and per-entry insertion allocate in proportion to the staged chunk count, which is the transient this change removes.
- **A reverse `BTreeMap` from layout to blob.** It would bound the misindex lookup, but its operation count cannot be observed, and its per-pair node share costs more than an AVL node.
