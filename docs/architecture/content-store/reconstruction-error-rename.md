# Whether `ContentReads::ReconstructionError` can be renamed

Status: investigation for
[#268](https://github.com/flyingrobots/keep/issues/268), dated 2026-12-05.
Every `path:line` below is at commit
`b45142aecfe913d9890857376008dcd40b9b2ab9` on `main`. This page reports what
exists and what a rename costs. It does not make the change (#269) and does
not design the name-set law (#288).

## Answer

- **Is a rename API-compatible? No.** `ContentReads` is public and unsealed.
  Renaming an associated type breaks every implementation outside the crate
  and every caller outside the crate that spells the name, and stable Rust
  1.96 has no alias, default or deprecation step that lets both spellings
  compile during a transition. A compiled experiment confirms each point
  ([Experiment](#experiment-what-rust-allows)).
- **A separate statement, not the same one:** no code outside this
  repository is known to name the associated type. The one known outside
  consumer is pinned to a commit that predates the trait. That makes the
  break cheap today. It does not make it compatible.
- **Is a rename semantically justified on its own? No.** The name is
  accurate, it is the regular member of the trait's five names, and Rust
  never resolves the bare name to the associated type. The one line a reader
  can stumble on, `type ReconstructionError = ReconstructionError;`, has an
  exact twin one line above it for the receipt, which is not in question.
- **The collision is a problem for a name-based check, not for a reader or
  the compiler.** The existing resolver already tells the two apart.
- **Narrower alternative:** a structural rule. An identifier in an
  associated-item position is never a use of a module item. Under that rule
  the name-set law records `admits` for the lawful fixtures and `detects`
  for the binding to an adapter item; no allowlist names any file or type.
- **Renaming the adapter type instead** is the more disruptive option: it has
  102 naming lines against 8, and the one known outside consumer names it.

Two points need a decision and are listed under
[Open questions](#open-questions).

## Facts

### The two things that share the name

| | Associated type | Adapter type |
| --- | --- | --- |
| Declaration | `src/store/reads.rs:27`, `type ReconstructionError: Error + 'static;` in `pub trait ContentReads` | `src/adapters/authenticated_read/reconstruction_error.rs:13`, `pub enum ReconstructionError` |
| Meaning | A slot: whatever error one backend returns when a reconstruction returns no receipt | One concrete error: the authenticated read's reconstruction failures |
| Public path | `<T as keep::ContentReads>::ReconstructionError` | `keep::ReconstructionError` (`src/adapters/mod.rs:11`, `src/lib.rs:253`) |

### Every site that names the associated type

```bash
git grep -n -E '(type |Self::|[A-Z]::|>::)ReconstructionError' -- '*.rs'
git grep -n -E 'ContentReads[[:space:]]*<'
```

The first search returns these eight lines and no others. The second, which
looks for the binding form `ContentReads<ReconstructionError = ..>`, returns
nothing.

| Site | Kind |
| --- | --- |
| `src/store/reads.rs:27` | Declaration |
| `src/store/reads.rs:49` | Projection `Self::ReconstructionError`, return type of `reconstruct` |
| `src/store/reads.rs:60` | Projection `Self::ReconstructionError`, return type of `reconstruct_layout` |
| `src/store/port_laws.rs:22` | Projection `C::ReconstructionError`, in the crate-private `RefusalOracle<C>` |
| `src/reference/port.rs:34` | Binding, to the adapter type `ReconstructionError` |
| `src/adapters/durable/port.rs:18` | Binding, to `DurableReadError` |
| `tests/refusal_payload/transfer_stop_laws.rs:46` | Binding, to `Infallible`, in an implementation outside the crate |
| `tests/adapter_layout_identity/durable_laws.rs:49` | Projection `<R as ContentReads>::ReconstructionError`, outside the crate |

The trait has three implementations (`git grep -n 'impl ContentReads'`):
`src/reference/port.rs:30`, `src/adapters/durable/port.rs:14` and
`tests/refusal_payload/transfer_stop_laws.rs:42`.

Three prose lines name the associated type:
`docs/architecture/layout-identity-derivation.md:446`,
`conformance/architecture-zoo/v1/README.md:187` and
`conformance/architecture-zoo/v1/ORIGIN.md:132`.

The associated type has no site in `xtask/`, `benchmark/`, `benches/`,
`fuzz/` or doc tests. `git grep -n -w ReconstructionError` finds 111 lines in 41 files.
Eight are the lines above and three are the prose lines. The adapter type is
named on 102 lines: 53 in `src`, 34 in `tests`, 2 in `benchmark`
(`benchmark/src/scenario_error.rs:9` and `:36`), 7 in `xtask`, 5 in
documentation and 1 in `CHANGELOG.md`. Two lines name both and are counted
in both groups: `src/reference/port.rs:34` and
`docs/architecture/layout-identity-derivation.md:446`. The 7 `xtask` lines
are entries and comments in
`xtask/src/source_structure/import_direction/tests/exception_list.rs` and
`xtask/src/source_structure/rationale.md:230`. `benches/` and `fuzz/` have
no line. The public generic callers of the trait, `transfer_layout`,
`transfer_blob`, `transfer_range` and `transfer_layout_range`
(`src/pipeline/transfer.rs:53`, `:74`, `:94`, `:116`), project the receipt
types and never spell the error: they box it into `TransferError::Read`
(`src/pipeline/transfer.rs:168`).

### Reachability from outside the crate

- The trait is public: `pub trait ContentReads` (`src/store/reads.rs:19`),
  re-exported by `pub use reads::ContentReads` (`src/store/mod.rs:30`) and
  `pub use store::{.. ContentReads ..}` (`src/lib.rs:245-247`), under no
  `cfg`.
- The trait is not sealed. It has no supertrait, and every type in its method
  signatures is public (`BlobId`, `LayoutId`, `ByteRange`,
  `&mut dyn Write`). `tests/refusal_payload/transfer_stop_laws.rs:42`
  implements it from an integration test, which is a separate crate, so the
  compiler has checked that an outside implementation is possible. The
  decision record `docs/adr/preserve-typed-storage-refusals.md:245` relies on
  this: "`ContentReads` is public and unsealed, so an implementation outside
  the crate is a public boundary too". `TransferSource`, by contrast, is
  sealed (`docs/architecture/content-store/rationale.md:26-28`).
- The crate is version `0.0.0` with `publish = false` (`Cargo.toml:3` and
  `:13`). `CHANGELOG.md:5-7` says the project intends to follow Semantic
  Versioning "after its public API and format compatibility policies are
  established".
- One outside consumer is known. The public repository `flyingrobots/echo`
  holds an experiment crate that depends on Keep by git revision
  (`experiments/echo-keep/Cargo.toml:22` at its commit `106e9b06`,
  `rev = "e316d71abd0813be6c84eb5c96bc2258a5f328f2"`). That Keep revision is
  an ancestor of the commit this page describes and has no
  `src/store/reads.rs`, so the consumer cannot name `ContentReads`, and it
  does not. It does name the adapter type: six lines in
  `experiments/echo-keep/src/reference_adapter/tests.rs` (`:5`, `:141`,
  `:171`, `:189`, `:238`, `:246`) import `keep::ReconstructionError`,
  downcast to it and match its variants `BlobMissing`, `ChunkMissing` and
  `LayoutDecode`.

### Experiment: what Rust allows

Each upstream variant below was compiled as a library with
`rustc 1.96.0 (ac68faa20 2026-05-25)`, edition 2024, and each consumer was
then compiled against it. The listings are abridged to the lines that
differ; every variant also defines the adapter enum and the method
`fn reconstruct(&self) -> Result<(), Self::..>`.

The consumers:

```rust
// implementor
impl ContentReads for Local {
    type ReconstructionError = Infallible;
    fn reconstruct(&self) -> Result<(), Infallible> { Ok(()) }
}

// caller that spells the name
pub type Refusal<V> = <V as ContentReads>::ReconstructionError;
pub fn short<V: ContentReads>(view: &V) -> Result<(), V::ReconstructionError> { view.reconstruct() }
pub fn bound<V: ContentReads<ReconstructionError = Infallible>>(view: &V) { .. }

// caller that never spells the name
pub fn inferred<V: ContentReads>(view: &V) -> bool { view.reconstruct().is_ok() }
pub fn boxed<V: ContentReads>(view: &V) -> Result<(), Box<dyn Error>> { view.reconstruct()?; Ok(()) }

// user of the adapter enum
use upstream::ReconstructionError;
impl From<ReconstructionError> for Wrapped { .. }
matches!(error, ReconstructionError::BlobMissing { requested } if *requested == 1)
```

Observed results:

| Upstream change | Implementor | Caller spelling the name | Caller not spelling it |
| --- | --- | --- | --- |
| None (baseline) | compiles | compiles | compiles |
| Rename: `type ReconstructError: Error + 'static;` | fails: `E0437` type `ReconstructionError` is not a member of trait `ContentReads`; `E0046` missing `ReconstructError` | fails: `E0220` twice, `E0576` | compiles |
| Both names, new one defaulted: `type ReconstructError: Error + 'static = Self::ReconstructionError;` | upstream itself fails: `E0658` associated type defaults are unstable | not reached | not reached |
| Both names, old one `#[deprecated]`, methods return the new one | fails: `E0046` missing `ReconstructError` | fails: `E0308`, with three deprecation warnings | compiles |
| Old trait unchanged; new trait `ContentReadsNext` with the new name and `impl<T: ContentReads + ?Sized> ContentReadsNext for T` | compiles | compiles | compiles |
| New trait `ContentReadsNext`; old trait kept and `impl<T: ContentReadsNext + ?Sized> ContentReads for T` | compiles | compiles | compiles |

What the table establishes:

- An associated type cannot be renamed in place without breaking
  implementors. There is no alias for an associated type on a trait.
- Stable Rust cannot give the new name a default equal to the old one.
- `#[deprecated]` on an associated type is accepted and warns at each use,
  but a second associated type with no default is itself a break for every
  implementor.
- The only transitions in which unchanged outside code keeps compiling add a
  second trait. In both, the old trait still declares
  `type ReconstructionError` in `src/store` until it is removed, so the
  collision stays for the whole transition, and removing the old trait is
  the same break, postponed.

The same experiment for the adapter enum:

| Upstream change | User of the adapter enum |
| --- | --- |
| Enum renamed; `#[deprecated] pub type ReconstructionError = NewName;` | compiles, 10 deprecation warnings; variant paths, patterns and `impl From<ReconstructionError>` all resolve through the alias |
| Enum renamed; `#[deprecated] pub use NewName as ReconstructionError;` | compiles, no warning |
| Enum renamed; old name removed | fails: `E0432`, `E0425`, `E0433` |

A type has a compatible transition and an associated type does not. The
transition keeps an item named `ReconstructionError` at the crate root that
resolves to an adapter type, so it also keeps the collision until the alias
is removed.

### What the checkers do with the collision today

- `cargo xtask source-structure-check` passes at this commit, with an empty
  exception list (`docs/architecture/content-store/rationale.md:78-86`). The
  resolver does not report `src/store/reads.rs` or
  `src/store/port_laws.rs`.
- The architecture zoo records the resolver's behaviour on fixtures modelled
  on this case (`conformance/architecture-zoo/v1/manifest.tsv`,
  `resolver.tsv`):

  | Fixture | Truth | Resolver |
  | --- | --- | --- |
  | `lawful-associated-type-projection` | lawful | `admits` |
  | `lawful-associated-type-projection-beside-glob` | lawful | `falsely-reports` |
  | `associated-type-bound-to-adapter-item` | violation | `detects` |
  | `lawful-associated-type-is-not-a-module-item` | lawful | `admits` |
  | `associated-type-projection-on-core-type` | violation | `cannot-enforce` |

  The `name_set` column of all five is `not-yet-run`.
- The governed directories are `src/store`, `src/pipeline` and
  `src/authenticated_read`. The files in them that contain the word are
  exactly two (`git grep -l -w ReconstructionError -- src/store src/pipeline
  src/authenticated_read`): `src/store/reads.rs` and
  `src/store/port_laws.rs`. A check that matches names alone reports those
  two files, which agrees with the two file-and-name pairs the issue cites.

### The sibling names

The trait's five associated types are `ReconstructionReceipt`,
`RangeReceipt`, `ContainsError`, `ReconstructionError` and `RangeError`
(`src/store/reads.rs:21-29`). The other governed traits add `Error`,
`Receipt` and `Staged` (`src/pipeline/sink.rs:52`, `src/store/staging.rs:26`,
`:28`, `:47`, `:51`). Of those eight names, only `ReconstructionError` is
also one of the 332 names in the `pub use adapters::{..}` items of
`src/lib.rs`.

- **`RangeError` has no collision.** `git grep -n -w RangeError` finds no
  Rust item of that name: only the associated type's own seven lines, two
  illustrative snippets in `docs/Rust Standards.md` (`:924`, `:1311`) and
  one prose line. The adapter type for range reads is `RangeReadError`.
- **`ReconstructionReceipt` shares its name with a crate-root type too.**
  `src/reference/port.rs:31` reads
  `type ReconstructionReceipt = ReconstructionReceipt;`. That type is owned
  by the core module `src/authenticated_read` (`src/lib.rs:254`), not by
  `adapters`, so no import-direction question arises.
- The adapter side is the irregular one: `RangeReadError` and
  `RangeReadReceipt`, but `ReconstructionError` and `ReconstructionReceipt`.

## Interpretation

### The collision as a reader meets it

Rust keeps associated types and module items apart by syntax. An associated
type is reachable only as `Self::Name`, `Param::Name`, `<T as Trait>::Name`,
or as the name on the left of `type Name` inside a `trait` or `impl` block.
A bare `ReconstructionError` always means the module item. No line in the
repository is ambiguous to the compiler, and all three lines in the governed
port files carry the `Self::` or `C::` qualifier.

A reader meets the two names together on one code line,
`src/reference/port.rs:34`, and in one sentence,
`docs/architecture/layout-identity-derivation.md:446`, which had to write
"the port's `ReconstructionError`" to say which it meant. The line above the
code line has the same shape for the receipt and has drawn no objection.
Binding an associated type to a type of the same name is ordinary Rust.

### Whether the name is right

The trait's doc comment for the type is "Why a reconstruction returned no
receipt" (`src/store/reads.rs:26`), and the methods that return it are
`reconstruct` and `reconstruct_layout`. The five names follow one scheme:
the operation's noun, then `Receipt` or `Error`. `ReconstructionError` fits
it. The existence of `RangeError` beside `RangeReadError` shows that a
shorter parallel name was available for one pair; it does not show that the
reconstruction pair is misnamed, because the difference comes from the
adapter type's name.

On this evidence the only reason to rename the associated type is the
checker.

### Candidate answers and what each costs

Every rename of the associated type edits the same eight code lines, breaks
outside implementors and spellers as the experiment shows, and leaves the
three prose lines describing a name that no longer exists.

| Candidate | What it would mean | Cost beyond the eight lines |
| --- | --- | --- |
| Keep `ReconstructionError` | The scheme stays regular | A name-based check needs the structural rule below |
| `ReconstructError` | Names the method instead of the operation's noun | Breaks the scheme: `ReconstructionReceipt` beside `ReconstructError`. Differs from the adapter type by three letters; `rustc` already offers it as "a similar name". No existing use |
| `ReconstructionRefusal` | Claims every failure is an evidenced refusal | False: the methods return "the backend's evidenced refusal or operational failure" (`src/store/reads.rs:44`). No existing use |
| `ReconstructionFailure` | Neutral between refusal and fault | Takes the name of a core type, `pub(crate) enum ReconstructionFailure` (`src/authenticated_read/reconstruction_failure.rs:8`), which no implementation binds it to. Moves the collision rather than removing it |
| Rename the adapter enum, for example to `ReconstructionReadError` | Makes the adapter pair regular: `RangeReadError`, `ReconstructionReadError` | 102 lines in this repository name the enum, including 34 in `tests` and 2 in `benchmark`; three source files are named `reconstruction_error*.rs`; the known outside consumer names it on six lines. A deprecated alias keeps outside code compiling but keeps the colliding name |
| Structural rule in the check | Nothing changes in the product | The name-set law must recognise associated-item positions; see below |

### The narrower alternative

A structural rule, not a list of names or files: an identifier is not a use
of a module item when it is

1. the name declared or bound by a `type Name` item directly inside a
   `trait` or `impl` block, or
2. the last segment of a path whose qualifier is `Self`, a generic type
   parameter of an enclosing item, or a qualified self type
   `<T as Trait>`.

The right-hand side of a binding is not covered by the rule and is still a
use: `type ReadError = crate::adapters::read::ReadError;` stays a violation
in a governed module. Under this rule the name-set law records, for the
zoo's fixtures:

| Fixture | Outcome the rule gives |
| --- | --- |
| `lawful-associated-type-projection` | `admits` |
| `associated-type-bound-to-adapter-item` | `detects` |
| `associated-type-projection-on-core-type` | `cannot-enforce`, as the resolver does: the adapter type is reached through a projection on a core type, and no name in the governed file is an adapter name |

The issue asks whether the record would be `cannot-enforce`. In the zoo's
vocabulary that word describes a violation passed in silence
(`conformance/architecture-zoo/v1/README.md:150-154`). A lawful tree that a
mechanism reports is `falsely-reports`. A name-set law without the rule
would record `falsely-reports` for `lawful-associated-type-projection`, and
would fail on `src/store/reads.rs` and `src/store/port_laws.rs`.

The rule's second clause must tell a generic parameter from a module or
alias of the same spelling. `C::ReconstructionError` is lawful when `C` is a
type parameter and a violation when `C` is `use crate as C;`. Whether the
name-set law can decide that at its intended size is a question for #288.

## Limits

- The experiment models the trait and the enum in a few lines each. It was
  not run against Keep itself, and the rename was not applied to any
  checkout.
- The search for outside consumers covered `flyingrobots/echo` and the
  workspace members. No registry or wider code search was run; the crate is
  unpublished, so a registry has nothing to find, but a private git
  dependency elsewhere would not have been seen.
- The 332 adapter names were extracted from the `pub use adapters::{..}`
  items of `src/lib.rs` by text, not from `rustdoc` output.
- The name-set law does not exist on `main`. Statements about what it would
  record are derived from the rule as written here and were not observed.
- Derived `Debug` output, golden fixtures and message strings were not
  searched for the adapter type's name beyond `git grep -w`.

## Open questions

1. **Does a break of an unsealed public trait count as acceptable while the
   crate is `0.0.0` and unpublished?** The ruling says "Do not break public
   APIs merely to satisfy a checker". This page finds the rename is a
   breaking change with no known affected code, and that the checker is the
   only reason for it. Whether that combination is "API-compatible" in the
   ruling's sense is the owner's call, and it sets the precedent the issue's
   Risks section warns about.
2. **Can the name-set law afford the structural rule?** If it cannot tell a
   type parameter from a module alias without growing toward the resolver,
   the choice is between a rename accepted as a deliberate break, a
   `falsely-reports` record that blocks the law, and retaining the resolver,
   which already admits this case.

## Next action

The approach of #269 follows from question 1. If the break is refused, #269
becomes "no rename; the name-set law carries the structural rule", and the
rule's fixtures already exist in the zoo. If the break is accepted, #269
renames the eight lines listed above and updates the three prose lines.
