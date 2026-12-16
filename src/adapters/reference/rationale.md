# Reference adapter internal decisions

## Commit adopts the staged chunk index

`ReferenceStore` keeps its committed chunks in `ReferenceChunkIndex` (`chunk_index.rs`): a singly linked list of generations, newest first, each owning one `BTreeMap<ChunkId, Box<[u8]>>` that a commit adopted whole. Staging already builds exactly that map for the chunks the store lacked. `publish` validates as before, removes from the staged map every identity the destination already holds, and links what remains in as a new generation. A commit therefore allocates one generation box (32 bytes) and never rebuilds the index entry by entry. Before #449 the commit moved each staged chunk into one store-wide map and freed the staging map, which allocated one new map entry per unique chunk on every commit path, stage + commit and `copy_layout` alike (inventory item I7 of the #422 working-memory audit).

The removal step keeps one invariant: an identity appears in at most one generation. Validation has already compared every such identity's staged bytes with the held bytes and refused `PublishError::ConflictingChunk` on a difference, so the removal only frees memory and cannot change which bytes an identity names. This is what keeps commit into another store, deduplication against already-stored chunks and capacity accounting unchanged: capacity is still charged only for the staged chunks the destination lacked, as `validate_pending_chunks` computes. An empty remainder is dropped instead of adopted, so a fully deduplicated commit adds no generation.

Refusal and atomicity are unchanged. Every check runs against the unchanged store before `publish` mutates anything; the staged map is consumed only after validation succeeds; and an abandoned `StagedBlob` drops its own map without touching the store.

### Lookup cost

`get` and `contains` walk the generations newest first, so a lookup costs O(G log n) for G generations of at most n chunks each, against O(log N) for one map. G grows by one per commit that brings a new chunk. That is acceptable for this adapter, which is in-memory, non-durable and exists as a reference for laws and small workloads ([ADR 0011](../../../docs/adr/0011-reference-store-is-an-adapter.md)); it is not a performance target. Every walk is iterative, and `Drop` unlinks the list in a loop, so a long chain of generations cannot exhaust the stack (`an_index_of_many_generations_drops_without_exhausting_the_stack`).

### Rejected and deferred

- **Merge the staged map into the store map.** `BTreeMap::append` and per-entry insertion both allocate nodes in proportion to the staged chunk count, which is the transient this change removes.
- **Swap maps when the store is empty.** It covers only the first commit into an empty store and leaves every later commit, and every copy into a populated store, proportional.
- **Compaction.** Merging generations to bound G would allocate in proportion to the merged chunk count. If it is ever wanted it must be a separate, explicit operation outside commit and copy, with its own allocation law. It is out of scope here.
- **A tree of individually boxed nodes (deferred to flyingrobots/keep#459).** An index whose chunks each live in their own boxed node, for example an intrusive AVL tree written without `unsafe`, lets commit move the staged nodes into the store's tree. That meets the same goal, no per-chunk allocation at commit, with O(log N) lookups and constant per-chunk overhead, and so removes the cost measured below. It is a larger change and is deferred to the follow-up issue.

### Measured cost of the generation chain

Review measured the chain in a release build with 100,000 one-chunk commits into one store. On `main` the run took 134 s in total, 30 s for the last 10,000 commits, and retained 904 bytes per commit. With this change it took 542 s, 112 s for the last 10,000, and retained 1,440 bytes per commit. The extra 536 bytes or so per commit is one mostly empty map node per generation. The time grows because every newly staged chunk misses in the index and so walks all G generations. `main` is already quadratic over commits, because `first_other_index` (`store.rs`) scans every blob on each commit; the chain makes that existing slowdown about four times worse. Memory stays bounded by capacity, because each generation holds at least one new chunk byte. The reference store is not a performance target ([ADR 0011](../../../docs/adr/0011-reference-store-is-an-adapter.md)), so this PR keeps the chain and leaves the bounded index to flyingrobots/keep#459.
