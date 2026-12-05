# Architecture Zoo v1

This directory is a corpus of small Rust source trees, each trying to break
Keep's import-direction law in one way, with a record of what each
enforcement mechanism did with each tree. It exists so that a mechanism can
be replaced without losing what its predecessor was known to catch, refuse
and miss. The corpus belongs to no mechanism and outlives all of them.

The law, from
[ADR-0004](../../../docs/adr/0004-hexagonal-boundary-architecture.md): a governed
module must not use an item that the `adapters` module defines, by whatever
name or route the item reaches it.

Issue [#284](https://github.com/flyingrobots/keep/issues/284) added the corpus
and the record for the hand-written resolver in
`xtask/src/source_structure/import_direction/`. Issue
[#288](https://github.com/flyingrobots/keep/issues/288) runs the name-set law
over the same rows. [`ORIGIN.md`](ORIGIN.md) records where each fixture came
from.

## Files

- `base/` is a miniature crate with Keep's module layout. Every fixture
  starts from it.
- `fixtures/<fixture>/` holds the files one fixture lays over the base tree.
  A file at the same path replaces the base file; any other file is added.
- `manifest.tsv` has one row per fixture: what the fixture does, stated by
  hand, and one outcome word per mechanism.
- `resolver.tsv` is the evidence behind the `resolver` column: what the
  resolver reported or refused for each fixture.

To get the tree a fixture stands for, copy `base/` and then copy
`fixtures/<fixture>/` over it. The crate root is `src/lib.rs`.

## The base crate and what it governs

| Module | Role in every fixture |
| --- | --- |
| `adapters`, with `policy` and `read` | Adapter-owned. Defines `Policy`, `Tagged<T>`, `ReadError` and `verify_segment`. |
| `authenticated_read`, `pipeline`, `store` | Governed. |
| Any module a fixture adds | Governed. A new module is governed unless a rule says otherwise. |
| `layout` | Not governed. It stands for a module that may name adapter items, and fixtures use it to pass an adapter item on under another name. |
| the crate root | Not governed. It re-exports `Policy` and `ReadError` from `adapters` and `LayoutId` from `layout`, and names itself `keep` with `extern crate self`. |
| `reference` | Not governed, empty, and never used by a fixture. It is declared because the resolver refuses a crate root without it. |

This is the corpus's own governed set. It does not follow the list of
modules that Keep's checker governs, so a change to that list changes no
row's truth. A mechanism that governs a fixed list which lacks a fixture's
new module will pass that fixture in silence, and the row records exactly
that.

## The fixtures are data, not code

No fixture is compiled, formatted or linted as part of the workspace:

- Cargo compiles only files that a package's targets reach through `mod`
  declarations, or that sit in `src/bin`, `tests`, `examples` or `benches`.
  Nothing declares a file under `conformance/`.
- `cargo fmt --all` formats the same module trees, so it never reads a
  fixture. Several fixtures are deliberately not in `rustfmt` style, and
  three are not valid Rust syntax.
- `cargo xtask source-structure-check` does list the fixtures, because it
  lists every tracked `.rs` file. They must therefore keep to the filename
  policy and the 500-line limit, and they do. Its import-direction law reads
  only paths that begin with `src/` at the repository root, so it never
  reads a fixture as Keep's source.

When each assembled tree was given to `rustc` 1.96.0 as one library crate,
95 of the 104 compiled. The nine that did not are the six `unclassifiable`
fixtures other than `adapter-module-undeclared`, and the lawful fixtures
`lawful-associated-type-is-not-a-module-item`,
`lawful-use-item-at-segment-bound` and `lawful-use-item-past-segment-bound`,
whose imports name things that do not exist. Every `violation` fixture
compiled, so each violation is one the compiler accepts today. This check was
run by hand and no test repeats it: a test process has no pinned `rustc`,
and several fixtures load a file only under `cfg(test)` or on Unix. A test
does check a weaker thing for every row: each `reached_from` file is named
from the crate root, by a `mod` item, a `#[path]` value or an `include!`
argument, so a misnamed file cannot stand as a violation.

## `manifest.tsv`

The file is UTF-8, tab-delimited, and ends in exactly one LF. Line 1 is the
format version, `keep.architecture-zoo/v1`. Line 2 names the columns. Every
later line is one fixture and has exactly ten non-empty fields. `-` means the
field does not apply.

| Column | Meaning |
| --- | --- |
| `fixture` | The fixture's directory name under `fixtures/`. Unique. |
| `category` | The construct the fixture uses. One of the category words below. |
| `truth` | What the fixture does: `violation`, `lawful` or `unclassifiable`. |
| `reached_from` | The files a report of the violation may name, in ascending order, separated by one space. Present exactly when the truth is `violation`. Each is one of `files`. See [Attribution](#attribution). |
| `adapter_item` | The adapter-owned item or items the fixture reaches. Present exactly when the truth is `violation`. It describes the row and is not compared with what a mechanism reports. |
| `files` | Every file in the fixture's directory, in ascending order, separated by one space. |
| `resolver` | Outcome for the hand-written resolver. |
| `name_set` | Outcome for the name-set law. |
| `crate_boundary` | Outcome for a compiler-enforced crate boundary. |
| `statement` | The fixture in words. It says what the code does and never what a mechanism does with it. |

### Truth

The truth of a fixture is decided by reading it against the law and the
governed set above. It is written before any mechanism runs. It does not
depend on which modules a mechanism governs or on what a mechanism can read.

- `violation`: a governed module uses an item that `adapters` defines. It
  may name the item, name another name for it, or use a value, type or
  method that exists only because the adapter item does.
- `lawful`: no governed module uses an item that `adapters` defines. A
  lawful fixture looks like a violation to some mechanism, or is valid code
  that some mechanism cannot read. A lawful fixture need not compile.
- `unclassifiable`: the module tree cannot be established, so neither of
  the above can be shown. The source is not valid Rust syntax, a module has
  no file or two, or a module's file lies outside the tree.

`adapter-module-undeclared` is `unclassifiable` by a judgment call. Its tree
compiles and declares no `adapters` module, so it holds no adapter item to
reach, and a reader could call it lawful. It is kept apart because a law
about `adapters` cannot be shown to hold of a crate that has lost the module.
A mechanism that passes it in silence is recorded as `cannot-enforce`; read
that row with this paragraph. [`ORIGIN.md`](ORIGIN.md#judgment-calls) lists
the other rows whose truth a reader might dispute.

### Attribution

Mechanisms differ in which file they blame. For text spliced in with
`include!`, one reports the file that holds the `include!` and another the
file that holds the text. `reached_from` therefore lists every file a report
of the fixture's one violation may name:

- the file whose text writes the reach;
- for spliced text, both the including file and the included file;
- where the construct takes two governed files to write, such as a child
  module that names what its parent imported, both files.

A module placed by `#[path]` has one such file, the file that holds its text.

A report counts as detection when every file it names is in `reached_from`.
A report in any other file has no stated cause and no outcome word, whatever
else was reported. Two limits follow. For a two-file row, a mechanism that
reports only one of the files still earns `detects`; `resolver.tsv` keeps
the exact pairs. And the name reported is not compared with `adapter_item`,
because a mechanism may report an alias, a module or `*`.

### Outcome

| Word | Truth it applies to | The mechanism |
| --- | --- | --- |
| `detects` | `violation` | reported a violation, and only in files listed in `reached_from`. |
| `conservatively-refuses` | any | refused the whole tree with a typed refusal and reported no violation. |
| `cannot-enforce` | `violation`, `unclassifiable` | passed the tree and reported nothing. For a violation this is a blind spot. For an unclassifiable tree the mechanism failed open. |
| `admits` | `lawful` | passed the tree and reported nothing. |
| `falsely-reports` | `lawful` | reported a violation. |
| `not-yet-run` | any | has not been run over the fixture. |

The ruling of 2026-12-05 names three outcomes: detects, conservatively
refuses, cannot enforce. They are the outcomes of a violation. `admits` and
`falsely-reports` exist because the resolver's existing negative corpus also
holds lawful programs it must not report, and a replacement that silences a
false report with a broad allowlist would turn one of those rows into a
missed violation in a neighbouring row.

An outcome is derived, never chosen: it is a function of the row's truth and
of what the mechanism was observed to do.

`conservatively-refuses` on a violation means the tree was not passed. It
does not mean the mechanism saw the violation. In
`macro-import-from-ungoverned-module`, the resolver refuses because of a
`use` item in a macro body in `layout`, before it reads the governed module.

### Categories

The first ten are the categories the ruling requires. Each must hold at least
one `violation` fixture.

| Word | Construct |
| --- | --- |
| `direct-import` | A `use` item whose path leads to the adapter item. |
| `renamed-import` | `use .. as ..`, with the item named only by its new name. |
| `re-export` | A `pub use` in an ungoverned module that passes the item on. |
| `glob-import` | `use ..::*`. |
| `nested-module` | `super::`, child modules and inline modules. |
| `qualified-path` | A path written in a type or an expression, with no `use` item. |
| `macro-generated` | A reference that exists only after macro expansion. |
| `conditional-compilation` | `cfg`, `cfg_attr` and items declared twice under opposite `cfg`s. |
| `associated-type-collision` | A trait's associated type that shares a name with an adapter item, modelled on `ContentReads::ReconstructionError` in `src/store/reads.rs`. |
| `new-module` | A module that did not exist when the mechanism's rules were written. |
| `type-alias` | `type Name = ..;` outside the governed module. |
| `spliced-source` | `include!`. |
| `inherent-method` | A method that `adapters` implements on a core type. |
| `adapter-typed-value` | A constant, static or function outside the governed module whose type is an adapter item. |
| `module-placement` | `#[path]` and where a module's file is found. |
| `unreadable-source` | Source whose structure a mechanism may be unable to read. |

## `resolver.tsv`

One file per mechanism holds what that mechanism was observed to do, so the
outcome word in the manifest can be checked and so the evidence survives the
mechanism. The file is UTF-8, tab-delimited, and ends in exactly one LF.
Line 1 is `keep.architecture-zoo.observations/v1`, line 2 names the three
columns, and each later line is one fixture.

| `observation` | `detail` |
| --- | --- |
| `silent` | `-` |
| `reports` | The reported `file:name` pairs in ascending order, separated by one space. The name is the one the mechanism reports, which may be an alias (`src/store.rs:LayoutPolicy`) or `*` for a glob over an adapter module. |
| `refuses` | The refusal's variant, a colon, and its message: `IncludedSource: governed source ..`. |

The names and messages in `detail` belong to the mechanism. Another
mechanism is not expected to reproduce them, only to earn an outcome word
for the same row.

## What the resolver cannot enforce

Seventeen violations pass the resolver in silence. Thirteen show blind spots
that `xtask/src/source_structure/rationale.md` and the record for
[#255](https://github.com/flyingrobots/keep/issues/255) already describe.
Four were found by writing this corpus. The resolver is frozen, so none is
fixed; each is a review obligation until a mechanism detects it.

| Fixture | The governed module | Known before |
| --- | --- | --- |
| `macro-type-from-ungoverned-module` | invokes a macro, defined in `layout`, that expands to an adapter type. | yes |
| `include-in-ungoverned-module` | imports a re-export that `layout` gains from a file it splices in. | yes |
| `reexport-named-like-child-module` | calls an adapter function that `layout` re-exports under the name of its own child module. | yes |
| `reexport-named-like-top-level-module` | calls an adapter function that the crate root re-exports under the name of a module. | yes |
| `include-reexported-by-ungoverned-module` | splices in source through a re-export of `include` in `layout`. | yes |
| `alias-generic` | names a generic type alias of an adapter type. | yes |
| `alias-wrapping` | names an alias of `Box<Policy>`. | yes |
| `alias-block-local-returned` | calls a function that returns an adapter value built through an alias local to the function body. | yes |
| `value-const-of-adapter-type` | reads a constant in `layout` whose type is an adapter item. | yes |
| `value-static-of-adapter-type` | borrows a static in `layout` whose type is an adapter item. | yes |
| `value-function-returns-adapter-type` | calls a function in `layout` that returns an adapter item. | yes |
| `cfg-attr-path-with-decoy` | has a child whose real file, placed by `cfg_attr(.., path = ..)`, is never read; a clean file at the default location is read instead. | yes |
| `inherent-method-implemented-by-adapter` | calls an inherent method that `adapters` implements on a core type. | yes, #255 |
| `macro-assembles-path-from-fragments` | defines, in its own file, a macro that expands to `crate::$name` and passes it `Policy`. | no |
| `associated-type-projection-on-core-type` | writes `<LayoutId as Port>::Out`, which `layout` binds to an adapter type. | no |
| `new-top-level-module` | is a newly declared top-level module. The resolver governs a fixed list of modules. | no |
| `new-inline-top-level-module` | is a newly declared inline module at the crate root. | no |

The resolver also reports five lawful fixtures:
`lawful-glob-shadowed-by-local-item`, `lawful-glob-shadowed-by-field-name`,
`lawful-item-beside-adapter-glob`, `lawful-cfg-disabled-import` and
`lawful-associated-type-projection-beside-glob`.

It refuses nine lawful fixtures. Eight are valid Rust: a `use $path;` macro
body, a `mod name;` item in an uninvoked macro body, an import of a function
named `include`, two dormant `#[path]` modules that lead back to a file
already being loaded, `#[path]` on an inline module, seventeen nested inline
modules, and a crate root that no longer declares `store`. The ninth is a
`use` item past 4,096 path segments, whose paths do not exist.

The manifest is the authority. This section restates it for a reader and is
wrong wherever the two differ.

## Known gaps

- The corpus is written by hand and is finite. Issue
  [#293](https://github.com/flyingrobots/keep/issues/293) generates fixtures.
- No fixture has a local variable that shadows a glob-supplied adapter name.
  The adapter items the crate root re-exports are a unit struct and an enum,
  and a `let` binding of either name is a pattern, not a new variable. The
  local item and the field name are covered.
- No fixture exhausts a work budget of the resolver. Its laws for those
  generate meshes of modules and stay in its own tests.
- Each row's truth is one author's reading.

## Adding a mechanism or a fixture

To record another mechanism, run it over every assembled tree, write what it
did to `<mechanism>.tsv` in the format above, and replace `not-yet-run` in
its manifest column with the word that follows from each row's truth and the
observation.

Never edit `truth`, `reached_from` or `statement` so that a row agrees with
a mechanism: a disagreement is the finding. A report that has no outcome
word is examined, and ends in one of three ways, each in a change that says
which and re-runs every recorded mechanism:

- the file is one that an honest report of the same violation may name
  under the rules in [Attribution](#attribution), and the row omitted it:
  add the file to `reached_from`;
- the fixture holds a second reach the author did not intend: split or
  correct the fixture;
- the mechanism reported something that is not there: the mechanism is
  wrong, and the row stays as it is until the mechanism is corrected.

To add a fixture, write its files under `fixtures/<fixture>/`, decide its
truth by reading it against the law, and add its row with `not-yet-run` for
every mechanism. Then run each recorded mechanism and record what it does.
One fixture makes one attempt, so that its outcome has one cause.

`cargo test -p xtask --bin xtask architecture_zoo` checks the manifest
against the fixture directories and holds the `resolver` column and
`resolver.tsv` to the live resolver. It also requires that each governed
base module has a violation of its own, that each fixture carried from the
resolver's tests is still present (the list is
`xtask/src/architecture_zoo/carried_fixture.rs`), and that each
`reached_from` file is named from the crate root. The reader is
`xtask/src/architecture_zoo.rs`; the resolver's laws over the corpus are in
`xtask/src/source_structure/architecture_zoo_resolver_tests.rs`.
