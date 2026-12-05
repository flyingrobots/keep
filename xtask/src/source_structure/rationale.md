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
boundary in ADR-0004: `src/reference`, `src/store`, `src/pipeline` and
`src/authenticated_read` must not name an item owned by `src/adapters`.
`import_direction.rs` owns the law and its governed-module list.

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

No Rust parser is in the `xtask` dependency graph and adding one was ruled
out, so the law uses its own lexer and `use`-tree expansion. It fails closed
on what it recognises but cannot resolve. An unterminated comment or
literal, a `use` item that is not a use tree, unbalanced braces, a module
with no file or two, a `#[path]` on an inline module, `include!` in a
governed module, and a missing governed or adapter module each return a
typed `ImportDirectionError`.

Blind spots, which remain review obligations:

- an import produced by expanding a macro that is defined outside the
  governed module is not seen, because macros are not expanded;
- `include!` in an ungoverned module hides what that module re-exports;
- `cfg` is not evaluated, so an import compiled for no configuration still
  counts, and a `#[cfg_attr(.., path = "..")]` module placement is not read,
  so that module is looked for at its default location;
- a local item that shadows a glob-imported adapter name is reported as the
  adapter name;
- the lexer has no fuzz target. It reads only this repository's tracked
  source through the structure check.

Existing violations are listed in `import_direction/import_exception.rs`,
each with its file, the adapter-owned name and the owning issue. An unlisted
import fails the check, and so does a listed import that no longer occurs.
A law pins the list to the 13 pairs and four type names it landed with, so
it can shrink but not grow without that law changing in review.

The law performs no write, changes no durable format or public API, and
grants no storage authority. It holds every `src/**/*.rs` file in memory at
once, each bounded to 1 MiB.
