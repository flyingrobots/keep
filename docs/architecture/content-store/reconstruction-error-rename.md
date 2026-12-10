# Whether `ContentReads::ReconstructionError` can be renamed

Status: investigation for
[#268](https://github.com/flyingrobots/keep/issues/268), dated 2026-12-05.
Every `path:line` below is at commit
`b45142aecfe913d9890857376008dcd40b9b2ab9` on `main`. This page reports what
exists and what a rename costs. It does not make the change (#269) and does
not design the name-set law (#288).

## Answer

- **Is a rename in place API-compatible? No.** `ContentReads` is public and
  unsealed. Renaming an associated type on the trait breaks every
  implementation outside the crate and every caller outside the crate that
  spells the name, and stable Rust 1.96 has no alias, default or deprecation
  step that lets both spellings compile on one trait. A compiled experiment
  confirms each point ([Experiment](#experiment-what-rust-allows)).
- **One transition keeps named-import and generic outside code compiling, and
  it is not a rename in place.** A file that glob-imports the crate root and
  calls a method on a concrete legacy implementor still breaks with `E0034`
  (see [the two-trait relocation](#the-two-trait-relocation)). A second trait carries the new name in `src/store`, and
  the trait named `ContentReads` moves, with the old name, to a module the
  import-direction law does not govern. It was compiled in a model only. It
  keeps two public traits, defines a port trait outside the port module, and
  postpones the break rather than removing it
  ([the two-trait relocation](#the-two-trait-relocation)).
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
  the compiler.** The existing resolver tells the two apart in the real tree
  and in the plain fixture. It is not exact: it falsely reports the same
  projection in a file that also glob-imports the crate root
  (`lawful-associated-type-projection-beside-glob`).
- **Narrower alternative:** a structural rule. An identifier in an
  associated-item position is never a use of a module item. Under that rule
  the name-set law records `admits` for the lawful fixtures and `detects`
  for the binding to an adapter item; no allowlist names any file or type.
- **Renaming the adapter type instead** is the more disruptive option: 95
  lines of Rust name it against 8 for the associated type (102 against 11
  when prose is counted), and the one known outside consumer names it.

Three points need a decision and are listed under
[Open questions](#open-questions).

## Facts

### The two things that share the name

| | Associated type | Adapter type |
| --- | --- | --- |
| Declaration | `src/store/reads.rs:27`, `type ReconstructionError: Error + 'static;` in `pub trait ContentReads` | `src/adapters/authenticated_read/reconstruction_error.rs:13`, `pub enum ReconstructionError` |
| Meaning | A slot: whatever error one backend returns when a reconstruction returns no receipt | One concrete error: the authenticated read's reconstruction failures |
| Public path | `<T as keep::ContentReads>::ReconstructionError` | `keep::ReconstructionError` (`src/adapters/mod.rs:11`, `src/lib.rs:253`) |

### Every site that names the associated type

Every search on this page names the commit, so it gives the same result at
any later head, where this page itself contains the words searched for.

```bash
git grep -n -E '(type |Self::|[A-Z]::|>::)ReconstructionError' b45142ae -- '*.rs'
git grep -n -E 'ContentReads[[:space:]]*<' b45142ae
```

The first search returns these eight lines and no others. The second, which
looks for the binding form `ContentReads<ReconstructionError = ..>`, returns
nothing.

The first pattern is correct in its result but not in general: `[A-Z]::`
matches a qualifier only by its last character, so it would miss a
projection through a type parameter with a lower-case ending, such as
`Store::ReconstructionError`. Two broader searches close that gap and find
nothing more:

```bash
git grep -n -o -h -E '[A-Za-z_>]+::ReconstructionError' b45142ae -- '*.rs'
git grep -n -E 'type[[:space:]]+ReconstructionError' b45142ae
```

The first prints every qualifier that precedes the name: `Self::` twice,
`C::` once and `ContentReads>::` once, which are the four projections in the
table, and `super::` four times, `reconstruction_error::` once and `keep::`
once, which are module paths to the adapter type. The second prints the
declaration and the three bindings.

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

The trait has three implementations
(`git grep -n 'impl ContentReads' b45142ae -- '*.rs'`):
`src/reference/port.rs:30`, `src/adapters/durable/port.rs:14` and
`tests/refusal_payload/transfer_stop_laws.rs:42`.

Three prose lines name the associated type:
`docs/architecture/layout-identity-derivation.md:446`,
`conformance/architecture-zoo/v1/README.md:187` and
`conformance/architecture-zoo/v1/ORIGIN.md:132`.

The associated type has no site in `xtask/`, `benchmark/`, `benches/`,
`fuzz/` or doc tests. `git grep -n -w ReconstructionError b45142ae` finds 111
lines in 41 files; 102 of the lines are in `*.rs` files.
Eight are the lines above and three are the prose lines. The adapter type is
named on 102 lines: 53 in `src`, 34 in `tests`, 2 in `benchmark`
(`benchmark/src/scenario_error.rs:9` and `:36`), 7 in `xtask`, 5 in
documentation and 1 in `CHANGELOG.md`. Two lines name both and are counted
in both groups: `src/reference/port.rs:34` and
`docs/architecture/layout-identity-derivation.md:446`. Like for like, the
adapter type is named on 95 lines of Rust and 7 of prose, and the associated
type on 8 lines of Rust and 3 of prose. The 7 `xtask` lines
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
then compiled against it. The listings here are abridged to the lines that
differ; every variant also defines the adapter enum and the method
`fn reconstruct(&self) -> Result<(), Self::..>`. The
[appendix](#appendix-experiment-sources) holds every source file in full and
the commands, so each count and error code below can be re-run.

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
- The only transitions in which unchanged outside code keeps compiling, for
  named imports and generic callers, add a second trait; a glob import of the
  crate root that calls a method on a concrete legacy implementor fails with
  `E0034`. The old trait still declares `type ReconstructionError`
  until it is removed, and removing it is the same break, postponed.
- Whether the collision stays during such a transition depends on where the
  old trait is defined. The two rows above model both traits in one module.
  If the old trait stays in `src/store`, the governed port module still
  holds the name. If it moves out, it does not: the next section shows that
  variant.

#### The two-trait relocation

The independent review of this page compiled a variant the table above did
not cover, and it was reproduced here with a second model
(`shim2.rs` in the appendix):

- the governed `store` module defines the new trait `ContentReadsNext`, with
  `type ReconstructError`;
- the governed `pipeline` module bounds its generic function on the new
  trait;
- an ungoverned module on the adapter side defines the trait named
  `ContentReads`, with `type ReconstructionError`, and
  `impl<T: ContentReads + ?Sized> ContentReadsNext for T`;
- the crate root re-exports both traits.

Observed with `rustc 1.96.0`:

| Consumer, unchanged from before the transition | Result |
| --- | --- |
| Implements `ContentReads` with `type ReconstructionError = Infallible;` | compiles |
| Spells `V::ReconstructionError`, `<V as ContentReads>::Receipt` and `ContentReads<ReconstructionError = Infallible>` | compiles |
| Passes a legacy implementor, concrete or generic, to the pipeline function bounded on the new trait, and names the result through the old trait | compiles |

The `store` and `pipeline` modules of the model contain the identifier
`ReconstructionError` zero times. One cost appeared in the model: code that
imports both traits and calls `reconstruct` on a concrete type fails with
`E0034`, multiple applicable items in scope, because both traits declare a
method of that name. A generic caller bounded on one trait compiles with
both imported. Code written before the transition that imports the one
trait by name is not affected. Code that uses `use upstream::*` is
affected: the new root re-export brings both traits into scope, so
`S.reconstruct()` on its concrete legacy implementor fails with `E0034`. The
same file compiles when the glob is replaced by `use upstream::ContentReads;`
(observed with `rustc 1.96.0` in a one-file model). The compatibility claim
above therefore holds for named imports and generic callers, not for a
caller that glob-imports the crate root and calls a method on a concrete
type.

What this variant is, stated as facts about it and not as a judgement:

- It keeps two public traits for as long as outside implementors are to keep
  compiling. Removing the legacy trait later is the same break as the
  rename.
- The public port trait `keep::ContentReads` would be defined outside
  `src/store`. `AGENTS.md` says ports name semantic capabilities, adapters
  own technologies and protocols, and core and port modules must not import
  adapters. The variant obeys the import direction: the adapter-side module
  imports the port and the port imports nothing from it. It does place a
  trait that names a semantic capability in the adapter layer, which those
  rules do not provide for, and `ContentReads` would become a name the
  governed modules may not use.
- It removes the collision only if the name-set law (#288) does not govern
  the module that receives the legacy trait. `src/adapters` and
  `src/reference` are ungoverned today
  (`docs/architecture/content-store/rationale.md:73-76`).
- It was shown in a model of a few lines. It was not applied to Keep, whose
  trait has five associated types, five methods, two implementations inside
  the crate and four public generic callers.

The same experiment for the adapter enum, with the consumer `enum_user.rs`
of the appendix, which names the type on ten occasions over nine lines:

| Upstream change | User of the adapter enum |
| --- | --- |
| Enum renamed; `#[deprecated] pub type ReconstructionError = NewName;` | compiles, 10 deprecation warnings, one for each occasion; variant paths, patterns and `impl From<ReconstructionError>` all resolve through the alias |
| Enum renamed; `#[deprecated] pub use NewName as ReconstructionError;` | compiles, no warning |
| Enum renamed; old name removed | fails with 3 errors: `E0432` at the import, and `E0425` and `E0433` at the two fully qualified paths |

The counts follow the consumer: one with no fully qualified path and nine
occasions gives 9 warnings and `E0432` alone, as the review observed.

A type has a compatible transition in place and an associated type does not.
The type's transition keeps an item named `ReconstructionError` at the crate root that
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
  exactly two (`git grep -l -w ReconstructionError b45142ae -- src/store
  src/pipeline src/authenticated_read`): `src/store/reads.rs` and
  `src/store/port_laws.rs`. A check that matches names alone reports those
  two files, which agrees with the two file-and-name pairs the issue cites.

### The sibling names

The trait's five associated types are `ReconstructionReceipt`,
`RangeReceipt`, `ContainsError`, `ReconstructionError` and `RangeError`
(`src/store/reads.rs:21-29`). The other governed traits add `Error`,
`Receipt` and `Staged` (`src/pipeline/sink.rs:52`, `src/store/staging.rs:26`,
`:28`, `:47`, `:51`). Of those eight names, only `ReconstructionError` is
also a name that `src/lib.rs` re-exports from `adapters`. That file has 12
`pub use adapters::` items: 11 with a braced list and one without,
`pub use adapters::StoreInitializationObserver;` (`src/lib.rs:89`). Together
they name 332 items, all distinct, counted from the text of the 12 items
with those under a `cfg` included.

- **`RangeError` has no collision.** `git grep -n -w RangeError b45142ae`
  finds no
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

Every rename in place of the associated type (the second, third and fourth
rows) edits the same eight code lines, breaks outside implementors and
spellers as the experiment shows, and leaves the three prose lines
describing a name that no longer exists.

| Candidate | What it would mean | Cost beyond the eight lines |
| --- | --- | --- |
| Keep `ReconstructionError` | The scheme stays regular | A name-based check needs the structural rule below |
| `ReconstructError` | Names the method instead of the operation's noun | Breaks the scheme: `ReconstructionReceipt` beside `ReconstructError`. Differs from the adapter type by three letters; `rustc` already offers it as "a similar name". No existing use |
| `ReconstructionRefusal` | Claims every failure is an evidenced refusal | False: the methods return "the backend's evidenced refusal or operational failure" (`src/store/reads.rs:44`). No existing use |
| `ReconstructionFailure` | Neutral between refusal and fault | Takes the name of a core type, `pub(crate) enum ReconstructionFailure` (`src/authenticated_read/reconstruction_failure.rs:8`), which no implementation binds it to. Moves the collision rather than removing it |
| Two-trait relocation: new trait with the new name in `src/store`, `ContentReads` moved to an ungoverned module, joined by a blanket implementation | The port has a new trait name as well as a new associated type name; `ContentReads` becomes a legacy surface | Named imports and generic callers keep compiling while both traits exist; a file that glob-imports the crate root and calls a method on a concrete legacy implementor fails with `E0034` (see above). Two public traits kept indefinitely; a port trait defined outside `src/store`; effective only while the name-set law does not govern the receiving module; `E0034` for code that imports both traits and calls a method on a concrete type; removing the legacy trait later is still a break. Shown in a model, not applied to Keep |
| Rename the adapter enum, for example to `ReconstructionReadError` | Makes the adapter pair regular: `RangeReadError`, `ReconstructionReadError` | 95 lines of Rust and 7 of prose in this repository name the enum, including 34 in `tests` and 2 in `benchmark`; three source files are named `reconstruction_error*.rs`; the known outside consumer names it on six lines. A deprecated alias keeps outside code compiling but keeps the colliding name |
| Structural rule in the check | Nothing changes in the product | The name-set law must recognise associated-item positions; see below |

### The narrower alternative

A structural rule, not a list of names or files: an identifier is not a use
of a module item when it is

1. the name declared or bound by a `type Name` item directly inside a
   `trait` or `impl` block, or
2. the last segment of a path whose qualifier is `Self`, a generic type
   parameter of an enclosing item, or a qualified self type
   `<T as Trait>`, or
3. the left-hand name of an associated-type equality binding in a bound,
   such as `ReadError` in
   `V: ContentReads<ReadError = Infallible>`.

The right-hand side of a binding is not covered by the rule and is still a
use: `type ReadError = crate::adapters::read::ReadError;` stays a violation
in a governed module. Under this rule the name-set law records, for the
zoo's fixtures:

| Fixture | Resolver today | Outcome the rule gives |
| --- | --- | --- |
| `lawful-associated-type-projection` | `admits` | `admits`: the name occurs only as `type ReadError`, `Self::ReadError` and `R::ReadError` |
| `lawful-associated-type-projection-beside-glob` | `falsely-reports` | `admits`, if the law counts a glob import of the crate root by the names the file then uses; the file uses `LayoutId` alone. That treatment of globs belongs to #288, not to this rule |
| `associated-type-equality-binding` (proposed; not in the zoo, so not run) | not run | `admits`: the name occurs only as the left-hand name in `V: ContentReads<ReadError = Infallible>`. Add this fixture together with the rule |
| `associated-type-bound-to-adapter-item` | `detects` | `detects`: the right-hand side `crate::adapters::read::ReadError` is a module path |
| `lawful-associated-type-is-not-a-module-item` | `admits` | `admits`: the file names `Out`, which is not an adapter item's name |
| `associated-type-projection-on-core-type` | `cannot-enforce` | `cannot-enforce`: the adapter type is reached through a projection on a core type, and no name in the governed file is an adapter name |

These outcomes are derived from the rule as written. None was observed.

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
- The 332 adapter names were extracted from the 12 `pub use adapters::`
  items of `src/lib.rs` by text, not from `rustdoc` output.
- The two-trait relocation was compiled in two small models, the review's
  and the one in the appendix, and the glob-import case in one more file
  (`shim2_glob.rs` in the appendix). None has Keep's five associated types,
  its receipts in public return types, or its two implementations inside
  the crate.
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
   which admits the real tree and the plain fixture.
3. **Is the two-trait relocation an acceptable shape for the port?** It is
   the one route found that changes the name in `src/store` while named imports and generic
   callers keep compiling. A glob import of the crate root that calls a method
   on a concrete legacy implementor breaks with `E0034`. It costs a second public trait with no planned end, and it
   defines the trait named `ContentReads` in the adapter layer. Whether the
   hexagonal rules admit a legacy port trait there, and whether a
   compatibility surface is wanted at version `0.0.0`, are decisions this
   page does not make.

## Next action

The approach of #269 follows from questions 1 and 3. If the break is refused
and the relocation is not wanted, #269 becomes "no rename; the name-set law
carries the structural rule", and the rule's fixtures already exist in the
zoo. If the break is accepted, #269 renames the eight lines listed above and
updates the three prose lines. If the relocation is chosen, #269 is a larger
card than a rename and needs its own scope.

## Appendix: experiment sources

The sources are printed in the page and not added as files, so this change
adds no file for the source-structure check to classify. Save each listing under the name in its heading, in
one empty directory.

Commands, with `rustc 1.96.0` first on `PATH`. The first builds one upstream
variant as `out/NAME/libupstream.rlib`; the second builds one consumer
against it.

```bash
NAME=v0
CONSUMER=implementor
mkdir -p "out/${NAME}"
rustc --edition 2024 --crate-type rlib --crate-name upstream "${NAME}.rs" --out-dir "out/${NAME}"
rustc --edition 2024 --crate-type rlib --crate-name consumer "${CONSUMER}.rs" \
  --extern "upstream=out/${NAME}/libupstream.rlib" --out-dir "out/${NAME}"
```

`v0` to `v8` were each built with `implementor`, `caller`,
`inferred_caller` and `enum_user`. `shim2` was built with `shim2_user`,
`shim2_both`, `shim2_concrete` and `shim2_glob`.

### Upstream variants

`common_enum.rs`, included by `v0` to `v5`:

```rust
#[derive(Debug)]
pub enum ReconstructionError { BlobMissing { requested: u8 } }
impl std::fmt::Display for ReconstructionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("missing") }
}
impl std::error::Error for ReconstructionError {}
```

`v0.rs`, the baseline:

```rust
use std::error::Error;
include!("common_enum.rs");
pub trait ContentReads {
    type ReconstructionError: Error + 'static;
    fn reconstruct(&self) -> Result<(), Self::ReconstructionError>;
}
```

`v1.rs`, the rename in place:

```rust
use std::error::Error;
include!("common_enum.rs");
pub trait ContentReads {
    type ReconstructError: Error + 'static;
    fn reconstruct(&self) -> Result<(), Self::ReconstructError>;
}
```

`v2.rs`, both names with a default:

```rust
use std::error::Error;
include!("common_enum.rs");
pub trait ContentReads {
    type ReconstructionError: Error + 'static;
    type ReconstructError: Error + 'static = Self::ReconstructionError;
    fn reconstruct(&self) -> Result<(), Self::ReconstructionError>;
}
```

`v3.rs`, both names, the old one deprecated:

```rust
use std::error::Error;
include!("common_enum.rs");
pub trait ContentReads {
    #[deprecated(note = "use ReconstructError")]
    type ReconstructionError: Error + 'static;
    type ReconstructError: Error + 'static;
    fn reconstruct(&self) -> Result<(), Self::ReconstructError>;
}
```

`v4.rs`, a new trait implemented for every implementor of the old one:

```rust
use std::error::Error;
include!("common_enum.rs");
pub trait ContentReads {
    type ReconstructionError: Error + 'static;
    fn reconstruct(&self) -> Result<(), Self::ReconstructionError>;
}
pub trait ContentReadsNext {
    type ReconstructError: Error + 'static;
    fn reconstruct_next(&self) -> Result<(), Self::ReconstructError>;
}
impl<T: ContentReads + ?Sized> ContentReadsNext for T {
    type ReconstructError = T::ReconstructionError;
    fn reconstruct_next(&self) -> Result<(), Self::ReconstructError> { self.reconstruct() }
}
```

`v5.rs`, the old trait implemented for every implementor of a new one:

```rust
use std::error::Error;
include!("common_enum.rs");
pub trait ContentReadsNext {
    type ReconstructError: Error + 'static;
    fn reconstruct_next(&self) -> Result<(), Self::ReconstructError>;
}
pub trait ContentReads {
    type ReconstructionError: Error + 'static;
    fn reconstruct(&self) -> Result<(), Self::ReconstructionError>;
}
impl<T: ContentReadsNext + ?Sized> ContentReads for T {
    type ReconstructionError = T::ReconstructError;
    fn reconstruct(&self) -> Result<(), Self::ReconstructionError> { self.reconstruct_next() }
}
```

`v6.rs`, the adapter enum renamed with a deprecated type alias:

```rust
use std::error::Error;
#[derive(Debug)]
pub enum AuthenticatedReconstructionError { BlobMissing { requested: u8 } }
impl std::fmt::Display for AuthenticatedReconstructionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("missing") }
}
impl Error for AuthenticatedReconstructionError {}
#[deprecated(note = "renamed to AuthenticatedReconstructionError")]
pub type ReconstructionError = AuthenticatedReconstructionError;
pub trait ContentReads {
    type ReconstructionError: Error + 'static;
    fn reconstruct(&self) -> Result<(), Self::ReconstructionError>;
}
```

`v7.rs` is `v6.rs` with the alias line replaced by
`pub use AuthenticatedReconstructionError as ReconstructionError;`, under
the same `#[deprecated]` attribute. `v8.rs` is `v6.rs` with the attribute
and the alias line removed.

`shim2.rs`, the two-trait relocation:

```rust
mod store {
    use std::error::Error;
    pub trait ContentReadsNext {
        type Receipt: Copy;
        type ReconstructError: Error + 'static;
        fn reconstruct(&self) -> Result<Self::Receipt, Self::ReconstructError>;
    }
}
mod pipeline {
    use crate::store::ContentReadsNext;
    use std::error::Error;
    pub fn transfer<V: ContentReadsNext + ?Sized>(view: &V) -> Result<V::Receipt, Box<dyn Error>> {
        Ok(view.reconstruct()?)
    }
}
mod adapters {
    use crate::store::ContentReadsNext;
    use std::error::Error;
    pub trait ContentReads {
        type Receipt: Copy;
        type ReconstructionError: Error + 'static;
        fn reconstruct(&self) -> Result<Self::Receipt, Self::ReconstructionError>;
    }
    impl<T: ContentReads + ?Sized> ContentReadsNext for T {
        type Receipt = T::Receipt;
        type ReconstructError = T::ReconstructionError;
        fn reconstruct(&self) -> Result<Self::Receipt, Self::ReconstructError> {
            ContentReads::reconstruct(self)
        }
    }
}
pub use adapters::ContentReads;
pub use pipeline::transfer;
pub use store::ContentReadsNext;
```

### Consumers

`implementor.rs`:

```rust
use std::convert::Infallible;
use upstream::ContentReads;
pub struct Local;
impl ContentReads for Local {
    type ReconstructionError = Infallible;
    fn reconstruct(&self) -> Result<(), Infallible> { Ok(()) }
}
```

`caller.rs`:

```rust
use std::convert::Infallible;
use upstream::ContentReads;
pub type Refusal<V> = <V as ContentReads>::ReconstructionError;
pub fn short<V: ContentReads>(view: &V) -> Result<(), V::ReconstructionError> { view.reconstruct() }
pub fn bound<V: ContentReads<ReconstructionError = Infallible>>(view: &V) { let _unused = view.reconstruct(); }
pub fn inferred<V: ContentReads>(view: &V) -> bool { view.reconstruct().is_ok() }
```

`inferred_caller.rs`:

```rust
use upstream::ContentReads;
pub fn inferred<V: ContentReads>(view: &V) -> bool { view.reconstruct().is_ok() }
pub fn boxed<V: ContentReads>(view: &V) -> Result<(), Box<dyn std::error::Error>> { view.reconstruct()?; Ok(()) }
```

`enum_user.rs`:

```rust
use upstream::ReconstructionError;
pub struct Wrapped(pub Box<ReconstructionError>);
impl From<ReconstructionError> for Wrapped {
    fn from(source: ReconstructionError) -> Self { Self(Box::new(source)) }
}
pub fn build() -> ReconstructionError { ReconstructionError::BlobMissing { requested: 1 } }
pub fn is_missing(error: &ReconstructionError) -> bool {
    matches!(error, ReconstructionError::BlobMissing { requested } if *requested == 1)
}
pub fn qualified(error: &upstream::ReconstructionError) -> bool {
    matches!(error, upstream::ReconstructionError::BlobMissing { .. })
}
```

`shim2_user.rs`, which compiles:

```rust
use std::convert::Infallible;
use std::error::Error;
use upstream::ContentReads;
pub struct Local;
impl ContentReads for Local {
    type Receipt = u8;
    type ReconstructionError = Infallible;
    fn reconstruct(&self) -> Result<u8, Infallible> { Ok(1) }
}
pub fn spelled<V: ContentReads>(view: &V) -> Result<V::Receipt, V::ReconstructionError> { view.reconstruct() }
pub fn bound<V: ContentReads<ReconstructionError = Infallible>>(view: &V) -> bool { view.reconstruct().is_ok() }
pub fn through_pipeline<V: ContentReads>(view: &V) -> Result<<V as ContentReads>::Receipt, Box<dyn Error>> {
    upstream::transfer(view)
}
pub fn concrete() -> Result<u8, Box<dyn Error>> { upstream::transfer(&Local) }
```

`shim2_both.rs`, which compiles with one unused-import warning:

```rust
use upstream::{ContentReads, ContentReadsNext};
pub fn both_in_scope<V: ContentReads>(view: &V) -> bool { view.reconstruct().is_ok() }
```

`shim2_concrete.rs`, which fails with `E0034`:

```rust
use std::convert::Infallible;
use upstream::{ContentReads, ContentReadsNext};
pub struct Local;
impl ContentReads for Local {
    type Receipt = u8;
    type ReconstructionError = Infallible;
    fn reconstruct(&self) -> Result<u8, Infallible> { Ok(1) }
}
pub fn concrete_call(local: &Local) -> bool { local.reconstruct().is_ok() }
pub fn new_name<V: ContentReadsNext>(view: &V) -> Result<V::Receipt, V::ReconstructError> { view.reconstruct() }
```

`shim2_glob.rs`, which fails with `E0034` through a glob import of the crate
root; replacing the glob with `use upstream::ContentReads;` makes it compile:

```rust
use upstream::*;
use std::convert::Infallible;
pub struct Local;
impl ContentReads for Local {
    type Receipt = u8;
    type ReconstructionError = Infallible;
    fn reconstruct(&self) -> Result<u8, Infallible> { Ok(1) }
}
pub fn glob_call(local: &Local) -> bool { local.reconstruct().is_ok() }
```
