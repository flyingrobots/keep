# Forbidden source basenames

The source checker owns literal filename policy for inventoried repository
sources. AGENTS.md forbids nine Rust filenames: `utils.rs`, `helpers.rs`,
`common.rs`, `misc.rs`, `shared.rs`, `manager.rs`, `service.rs`, `types.rs`
and `models.rs`. Completed roadmap task T-10.2 requires this enforcement.

Admission compares the final path component with those exact names after
regular-file and tracked-mode admission. It does not interpret prefixes,
parent directory names or case variants as new prohibitions. This preserves
semantic filenames such as `segment_header.rs` and `storage_models.rs`.
Existing inventory scope, root identity, no-follow opens, Python refusals and
line-size checks retain their behavior.

A forbidden name returns `ForbiddenFilename` with its repository-relative
path. Diagnostics escape control characters. Selection is deterministic;
this check performs no write, changes no durable format or API, and grants no
storage authority. Its additional work is a fixed nine-name comparison per
admitted source path, with allocation only when building a refusal.

The full-checker regression failed before the gate and passes afterward.
Independent policy cases cover every prohibited name at three parent depths;
negative cases protect prefixed names and directory names. A real CLI probe
in copied Docker source refuses `src/utils.rs`, and the clean source passes
again after removing that fixture. All 41 existing/new source laws pass in
Docker debug and release. No native tests or writable host Git mount were
used. No performance or full-workspace test claim is made.

## Import direction

The source checker also owns the import-direction law for the hexagonal
boundary in ADR-0004: `src/store`, `src/pipeline` and
`src/authenticated_read` must not name an item owned by `src/adapters`.
The reference store is an adapter (ruling on #255) and lives in
`src/adapters/reference` (#289), so the law does not govern it and refuses a
governed module that names one of its items. "Adapter" has one meaning in
the law: an item under `src/adapters`.
`import_direction.rs` owns the law and its governed-module list.

The law is a tripwire, not a proof. I land it to catch an inward dependency
that a contributor writes by accident: a plain, renamed, grouped or glob
import, a `super::` or inline path, a re-export chain, in production or test
code. It resolves names without namespaces, macro expansion or an item
table, so it can be evaded deliberately, and I will not harden it against
that. A guarantee would have to come from the compiler, for example by
putting the core and port modules in their own crate.

A search for the text `crate::adapters` was rejected, because the crate root
re-exports adapter items and a governed module reaches them as `crate::Name`.
The law instead follows `mod` declarations from `src/lib.rs`, the way the
compiler finds modules, and resolves each `use` leaf and each qualified path
through renames, globs, `self::` and `super::`, the crate's `extern crate
self` alias and re-exports by any module outside `adapters`. The adapter
module is never opened: any path that resolves into it is adapter-owned.

Test modules are in scope. The law evaluates no `cfg`, so excluding test
code would rest on a guess, and a core test that needs an adapter type shows
the same inward-dependency debt as the code it tests.

A module-level `type Name = path;` is read as a binding of `Name`, so a
plain alias of an adapter item in any module outside `adapters` is followed.
`extern crate self as name;` binds `name` in the module that declares it.
A `#[path]` value is read after its string escapes are decoded, and inside
an inline module it starts at that module's directory, as the compiler
reads it. In `use {::a, b};` each leaf keeps its own anchor. When a glob's
names are collected from a module, a named binding there shadows a glob
that supplies the same name. When two globs in one module supply the same
name, as under opposite `cfg`s, the adapter-owned one wins. An inline
`mod adapters { .. }` is the same boundary as a file-backed one: recorded,
never opened.
A raw identifier denotes the same name as its plain spelling
(`crate::r#Name` is `crate::Name`) and is never a keyword, so `r#use`
introduces no item.

No Rust parser is in the `xtask` dependency graph and adding one was ruled
out, so the law uses its own lexer and `use`-tree expansion. It refuses
these constructs with a typed `ImportDirectionError` instead of guessing:

- an unterminated comment, string or character literal;
- a `use` item that is not a use tree, one nested past 16 groups, or one
  whose leaves together spell more than 4,096 path segments;
- unbalanced braces, and inline modules nested past 16 levels;
- a `mod name;` with no file or with two candidate files;
- one module placed in two different files;
- a `mod` whose file is already being loaded above it, such as a dormant
  `#[cfg(any())] #[path = "self.rs"] mod again;`, which would otherwise be
  read without end. The same file on two separate branches is admitted;
- a path whose resolution nests past 16 lookups, or a glob whose names are
  collected through more than 16 chained globs;
- a module walk that reads more than 2,000 module files, or the resolution
  of one written path or one glob that spends more than 1,000 lookups;
- `#[path]` on an inline module, and an absolute `#[path]` value, which
  names a file outside the repository;
- `include!` in a governed module, under any qualification or raw
  spelling, and any `use` leaf there whose final segment is `include`, so
  a rename cannot splice source in under another name;
- a source that is not UTF-8 or exceeds 1 MiB;
- a crate root that no longer declares a governed module or `adapters`.

That list is what the law refuses. It is not a claim that every construct
the law cannot resolve is refused: the blind spots below pass silently.

Known blind spots, which remain review obligations. The list records what
has been found, and is not claimed to be complete:

- an import produced by expanding a macro that is defined outside the
  governed module is not seen, because macros are not expanded;
- `include!` in an ungoverned module hides what that module re-exports;
- a re-export in an ungoverned module that shares its name with a child
  module there is not followed, because the resolver gives the module
  precedence and has no value namespace: after
  `pub(crate) mod helper {}` and
  `pub(crate) use crate::adapters::verify_segment as helper;` in `src/blob`,
  a governed `crate::blob::helper` passes, and so does a governed
  `crate::gc` after `pub use adapters::verify_segment as gc;` in the crate
  root;
- `include` re-exported by an ungoverned module is not refused: after
  `pub(crate) use core::include as inc;` in `src/blob`, a governed
  `crate::blob::inc!("x.rs")` passes;
- a type alias that is generic, sits inside a block, or wraps the adapter
  type in another type (`type A = Box<adapters::X>;`) binds nothing, and a
  `const`, `static` or function that returns an adapter value is not a name
  for its type;
- `cfg` is not evaluated, so an import compiled for no configuration still
  counts, and a `#[cfg_attr(.., path = "..")]` module placement is not read,
  so that module is looked for at its default location.

Known false positives, all in the refusing direction:

- with `use module::*;`, every identifier in the file that equals an
  adapter-owned name bound in `module` is reported, including a local
  variable, field or item of that name that shadows the glob;
- a glob over an adapter module or adapter item (`use crate::Error::*;`,
  where `Error` is adapter-owned) is reported as `*`, and any other file
  that names something through that module, by path or by its own glob, has
  that name reported as adapter-owned as well, because adapter names are
  never enumerated.

The structure refusals reach every module outside `adapters`, not only the
governed three, because the whole tree is read to resolve re-exports. Valid
Rust that is refused today includes a `macro_rules!` body that contains a
`use` item with a metavariable (`use $crate::x;`, `use $path;`), a macro body
that contains `mod name;` for a file that does not exist, a
`#[cfg_attr(.., path = "..")]` module with no file at its default location,
and one module placed in two files by `cfg`
(`#[cfg(unix)] #[path = "unix.rs"] mod imp;` beside
`#[cfg(not(unix))] #[path = "other.rs"] mod imp;`), which returns
`ModuleDeclaredTwice`. For the last, give the two modules different names
and re-export the chosen one under `cfg`, or keep the pair inside
`src/adapters`, where platform code belongs. A governed module that imports
an ordinary item literally named `include`, such as a function, is refused
too, because the law cannot tell it from the macro; rename the item.
When one of these fires on valid code, do not weaken the law in passing:
move the construct into `src/adapters` if it belongs there, or spell it so
that the `use` or `mod` is not inside the macro body, or extend the scanner
with a law for the new form in its own change. Refusals carry the file but
no line number, because tokens carry no position.

`import_direction/name_resolution.rs` (361 lines),
`import_direction/module_source.rs` (333 lines) and
`import_direction/crate_modules.rs` (322 lines) are past the 300-line
review threshold. The
natural splits are to move `type_alias` and `crate_alias` into a module that
owns alias bindings, and the glob-name collection out of name resolution;
the next change that touches either file should make its split.

Two lexical limits are accepted and not fixed here.
[ADR-0012](../../../docs/adr/0012-compiler-enforced-import-direction.md)
freezes this resolver: it gets no feature development, and it stays
operational until its replacement passes that record's acceptance gate.

- Line endings are not normalised. The repository's tracked sources use
  LF; in a CRLF checkout, a `#[path]` value split across a backslash
  continuation keeps its carriage return and the module is refused as
  missing its file.
- Identifiers are recognised with `char::is_alphabetic` and
  `char::is_alphanumeric`, not Unicode `XID_Start` and `XID_Continue`, and
  are not NFC-normalised, because `xtask` has no dependency that carries
  those tables. The repository's identifiers are ASCII. A non-ASCII
  identifier may be split differently from the compiler and refused as a
  malformed import, or two spellings of one name may not match.

The resolver's behaviour is recorded outside its own code in the
[architecture zoo](../../../conformance/architecture-zoo/v1/README.md): 104
fixture trees, each with a hand-stated truth and the outcome the resolver
earns for it. The record holds a fixture for each blind spot listed above,
and four blind spots that writing the corpus found: a macro in the governed
file that assembles a path from fragments, a projection through a core type,
and a newly declared top-level module, file-backed or inline. The
resolver is frozen while #251 is open, so those are recorded and not fixed.
A mechanism that replaces this resolver is run over the same rows, and a row
it handles more weakly needs a stated reason.

The law has no fuzz target and no property test. I accepted this as a
deviation from the repository rule that every parser and decoder is fuzzed;
the decision is recorded on PR #239. The deviation covers this frozen
resolver only: ADR-0012 withdraws it for the replacement, which must be
fuzzed. The reasons:
the lexer reads only this repository's own tracked source through the
structure check, each file is capped at 1 MiB, and every recursion is
bounded in depth and in work by typed refusals the code enforces. `use`
groups and inline modules nest at most 16 levels, and one `use` item
expands to at most 4,096 path segments. Name resolution nests at
most 16 lookups, and a glob's names are collected through at most 16
chained globs. One walk reads at most 2,000 module files, and resolving one
written path or one glob spends at most 1,000 lookups. It is not a
precedent for any parser of stored or external bytes.

The two work budgets exist because nothing is memoised. A file shared by
`#[path]` is read once for every module path that reaches it, and a missing
name is sought along every ordering of modules that re-export from each
other, so valid Rust can multiply the work without any cycle and without
nesting deeply. The budgets are counters, chosen from a measurement of the
committed tree when they landed: the walk read 132 module files, against a
budget of 2,000, and the costliest single resolution spent 14 lookups,
against a budget of 1,000. A tree that legitimately outgrows a budget
should raise it in a change that records the new measurement, or give the
resolver a memo table in a change of its own.

Violations are listed in the register of architectural exceptions,
`exception_register.rs`, described under
[Architectural exceptions](#architectural-exceptions). The law holds the
register to what it observes, in both directions: an import that no entry
lists fails the check, and so does an entry whose import no longer occurs.
The register is empty. It landed with 13 file-and-name pairs: 11 in
`src/reference`, where the reference store then lived, and 2 in a test file
under `src/store` that ran the port laws against the reference store. All 13
retired when the law stopped governing `src/reference` and that test file
moved beside the reference store (#281); none was replaced. The reference
store has since moved to `src/adapters/reference` (#289).
The law performs no write, changes no durable format or public API, and
grants no storage authority. It holds every `src/**/*.rs` file in memory at
once, each bounded to 1 MiB.

## Architectural exceptions

An architectural exception lets one file write one name that an
architectural law would otherwise refuse. The count of exceptions may fall
and may not rise without a decision record, and the target is zero (ruling
of 2026-12-05, idea 5; #285). Five modules carry the rule:

- `architectural_exception.rs` owns the record. It has five required fields:
  a scope of one file and one name, an owner, a rationale, a retirement
  issue and the decision record it cites.
- `exception_record_error.rs` owns the typed refusal of a record and its
  diagnostic.
- `decision_record.rs` owns which paths are numbered decision records, their
  text, and whether a record names a scope.
- `exception_register.rs` owns the committed list, which is empty.
- `exception_ratchet.rs` owns `EXCEPTION_CEILING`, a literal `0`, the law
  that holds the register to it, and the `AdmittedRegister` that law
  returns.

`cargo xtask source-structure-check` refuses the tree, and the same laws
run under `cargo test -p xtask`, when:

- the register lists more entries than the ceiling. The ceiling is written
  by hand and is never derived from the register;
- the register lists fewer entries than the ceiling. Retiring an entry
  lowers the ceiling in the same change, so no slack is left for a later
  entry to use;
- an entry's scope is not one repository-relative `.rs` file and one
  identifier. A directory, a pattern, `*`, a path and a list of names are
  all refused, so an entry cannot become a name-based allowlist;
- an entry's owner is not one GitHub login, its rationale is empty or
  blank, or its retirement issue is not written `owner/repo#N`;
- the decision record an entry cites is not written
  `docs/adr/NNNN-slug.md`, or the repository holds no file at that path;
- the cited record does not name the entry's scope. A record names a scope
  when one line of its text holds the file path in backticks and the item
  name in backticks, each exactly as the entry writes it. The pair is what
  is bound: a record that names the file on one line and the name on
  another, each perhaps paired with something else, is refused, and the
  refusal says the record must name both on one line;
- two neighbouring entries are not in strictly ascending order of file and
  name, which also refuses one scope listed twice;
- a numbered decision record is not a regular file (a symbolic link is
  refused and named as a decision record), is not UTF-8, or exceeds 1 MiB. The check reads every numbered record through
  the source inventory, whether or not an entry cites it, and fails closed.

An entry that omits a field does not compile: the record has no default and
no constructor that fills a field in. Every refusal names the file to edit:
`exception_register.rs` for an entry and `exception_ratchet.rs` for the
ceiling, by repository-relative path.

The count alone is not the ratchet. With a non-empty register, removing one
entry and adding another leaves the count and the ceiling unchanged. The
scope binding refuses that swap: the new entry's file and name must appear
together on one line of the record it cites. So a new, changed or swapped
scope needs an edit under `docs/adr/`, unless a line of the cited record
already holds that file and that name, for whatever purpose the line was
written. That edit is the reviewed change the rule asks for. The binding
also refuses an entry that cites a record written about something else.

To add an exception, write the decision record first, naming the file and
the item in backticks on one line. Markdown may wrap a sentence; keep the
two on the same source line, for example as one list item per scope. Then add the entry, citing that record, and raise
`EXCEPTION_CEILING` by one in the same pull request. That is three places:
the record, the register and the ceiling. The check that consumes the
register must also observe what the entry covers: the import-direction law
refuses an entry it does not observe as stale.

`hold` returns an `AdmittedRegister`, and nothing else can build one. The
import-direction law takes that type, so it cannot be given a list the
ratchet has not checked, whatever order the calling code is written in.
An `AdmittedRegister` witnesses the record law, the order law and the
ceiling that `hold` was given, not `EXCEPTION_CEILING` as such. The one
production caller, `source_structure::check`, passes `EXCEPTION_CEILING`;
tests pass other ceilings to reach the laws behind the count.

The owner, the retirement issue and the record path are plain string
fields by choice, held to their form by the record law when the ratchet
runs. A `const fn` constructor could reject a malformed literal at compile
time. I keep one law and one typed refusal for every field instead, so the
checks are not split between the compiler and the ratchet and every
refusal reads the same way in a CI log.

The register serves one law today. The import-direction law reports every
entry it does not observe as stale, so it treats the whole register as its
own. A second law that needs exceptions must not share the register as it
is: the record first needs a field that says which law an entry belongs
to, and each law must then read only its own entries.

The 13 pairs the import-direction law landed with were held by a
hand-written set that every entry had to belong to. That set is removed.
It admitted any of its pairs without changing, so the two pairs for
`src/store/reference_port_tests.rs` could have been listed again in a
change that touched only the list. The ceiling and the scope binding
refuse that.

What these laws do not establish, and review still owes:

- that a person accepted the cited record. The law checks that a numbered
  record exists and names the scope. It does not read the record's status,
  because the author of an entry can type that word as easily as the
  entry; who merged the record, and whether they meant to permit this
  exception, is visible only in review;
- that the record line is a permission. A line that names the file and
  the item for another purpose satisfies the rule: a line that forbids the
  exception, a line in a list of examples, or a line written for an entry
  that has since retired. An entry can therefore be added, or moved to
  such a scope, with no edit under `docs/adr/`;
- that the record is tracked. Records are found through the source
  inventory, which includes files that are present and not yet tracked;
- that the retirement issue exists or is open. The check performs no
  network access;
- that the owner is a real account, or that the rationale is a good one.

When a source file exceeds the line limit, the check reports the line-limit
violations and does not show a ratchet or import-direction refusal found in
the same run. The command still fails; the ratchet refusal appears once the
line-limit violations are fixed. A decision record that cannot be read is
reported before either.

An empty register behind a ceiling of zero looks like dead code. It stays
because it is the only thing that makes a first exception a reviewed
decision and not a one-line edit, and because the designations the
name-set law will need (#288) are recorded with the same record type.
