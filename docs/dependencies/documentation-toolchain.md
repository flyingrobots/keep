# Documentation Validation Toolchain

## Purpose

Keep uses four development-only tools to enforce deterministic documentation,
schema and GitHub Actions facts:

- `markdownlint-cli2` 0.24.2 validates Markdown structure;
- `lychee` 0.21.0 validates local links and fragments with network access
  disabled;
- `actionlint` 1.7.12 validates GitHub Actions syntax and expressions;
- `@jirutka/ajv-cli` 6.0.0, running `ajv` 8.20.0, validates the Architecture Witness fixtures against the record's JSON Schema, Draft 2020-12, in strict mode.

These tools execute only in contributor environments and the unprivileged,
read-only `documentation` CI job. They do not enter the Rust dependency graph,
production binaries, public APIs, durable formats, or content identity.

## Admission boundary

The CI job pins Node.js 24.18.0 and installs exact tool releases. The committed
`scripts/documentation-tools/package-lock.json` pins every Markdownlint
transitive archive and Subresource Integrity digest. The installer uses
`npm ci` with lifecycle scripts disabled and refuses lockfile drift.
`markdownlint-cli2` 0.24.2 admits `js-yaml` 5.5.0, `smol-toml` 1.9.1 and `markdown-it` 15.0.3. The production documentation command supplies explicit Git-selected paths with `--no-globs`; its bounded runner reports tool failure rather than admitting failed validation.

`@jirutka/ajv-cli` 6.0.0 and `ajv` 8.20.0 are pinned exactly as direct dependencies in `scripts/documentation-tools/package.json`. The Rust boundary requires both versions in the manifest and the lock, and refuses a lock that nests a second `ajv` under the command line, so the command line always runs the pinned validator. The command line is used rather than a script of Keep's own because the repository holds no JavaScript; it is a maintained fork of the unmaintained `ajv-cli` 5.0.0, whose lock graph would add `fast-json-patch` 2.x ([GHSA-8gh8-hqwg-xf34](https://github.com/advisories/GHSA-8gh8-hqwg-xf34), high), `glob` 7 and a second `js-yaml`. The fork adds 15 packages, all under MIT, ISC, BSD-2-Clause, BSD-3-Clause or Apache-2.0 licences, and no `npm audit` report. The check runs `ajv validate --spec draft2020 --strict true --all-errors --errors jsonpath -s docs/formats/architecture-witness/keep.architecture.witness.schema.json --` from the repository snapshot: once over the fixtures that must validate, which must each print `<path> valid`, and once per fixture that must not, which must exit with code 1 and print `<path> invalid`. A schema that does not compile also exits with code 1 but prints no `invalid` line, so it is refused, not counted as a rejection. The fixture lists are in `xtask/src/documentation_integrity/execution/witness_schema.rs`; a test requires them to equal the committed fixture files.

`scripts/install_documentation_tools.sh` verifies the native release archives
before extraction:

| Tool archive | SHA-256 |
| --- | --- |
| `actionlint_1.7.12_linux_amd64.tar.gz` | `8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8` |
| `lychee-x86_64-unknown-linux-gnu.tar.gz` | `a06547250f10021dcafc6ed5bb20fca75835b65711745b63cfdda34c29ff6a73` |

The Rust `cargo xtask documentation-integrity-check` boundary verifies the
structure and exact BLAKE3 digest of the committed Node lock artifact and the
exact BLAKE3 digest of the reviewed installer. The byte-exact lock admission
refuses altered, omitted, or additional package records. The boundary parses
the CI workflow as YAML and admits only reviewed, unguarded `run` fields from
the documentation job, then verifies each executable's reported version
before admitting its output as evidence. A missing tool, changed archive,
unexpected version, empty input corpus, guarded or unreviewed command, or tool
failure refuses the check.

## Determinism and network posture

The Rust task derives the Markdown and workflow inputs from Git's tracked and
repository-nonignored source paths. Generated Rustdoc, build outputs, ignored
fuzz artifacts, ignored vendor trees, and user-global ignore policy cannot
enter either input set. Missing tracked paths are treated as pending
deletions; Git-trackable nonregular paths such as symlinks and tracked paths
replaced by FIFOs are refused. Non-trackable special files cannot enter the
Git-selected corpus.

Each Git path inventory runs in a dedicated process group under a two-minute
deadline that covers the child and both output readers. Standard output retains
at most the 16 MiB path-stream bound, and diagnostics retain at most 64 KiB. A
timeout, terminal signal, reader failure, or exceeded bound terminates the
whole group and reaps the child before the task refuses.

Inventory commands also clear the inherited environment. They admit only the
executable search path, the `C` locale, null system and global Git
configuration, and disabled optional locking. Repository directory, worktree,
index, object, and configuration overrides therefore cannot redirect the
selected path set, and read-only inventory cannot opportunistically refresh
the index.

Documentation corpus tests construct their Git fixtures through the same
bounded process authority. Each fixture command runs in a dedicated process
group with a two-minute deadline and null output streams, so a stalled command
or descendant cannot outlive the test boundary. The helper clears the inherited
environment, then admits only the ambient executable search path, the `C`
locale, and explicit null system and global Git configuration. Ambient Git
directory, worktree, index, object, and configuration variables cannot redirect
a fixture.

Git inventory and each validation tool start through one retained repository
directory handle. Child-only setup changes directory through that handle after
fork and before exec; the parent working directory does not change. Replacing
the configured repository path, running checks against a substitute, and
restoring the original path cannot redirect either corpus selection or
validation.

Each validation tool also starts from an empty process environment. The runner
admits only the ambient executable search path needed to locate the pinned
tools and the `C` locale needed for deterministic diagnostics. Variables such
as `NODE_OPTIONS`, Git repository overrides, runtime preload hooks, and
host-specific configuration cannot enter validation-tool execution.

Each selected source also retains its device, inode, size, modification time,
and change time. The Rust boundary reopens every path through the retained
repository capability and compares that identity before and after each
external tool. A source replacement, in-place mutation, or
substitute-then-restore sequence refuses the corpus instead of admitting tool
output from ambiguous bytes.

The workflow checker disables `actionlint`'s optional `shellcheck` and
`pyflakes` integrations. Neither auxiliary executable is admitted or pinned by
this toolchain, so ambient PATH contents cannot expand the validation boundary.

Lychee runs with `--offline` and `--include-fragments`. It checks local
destinations and anchors while excluding external network requests. External
website availability, DNS, redirects, rate limits, and certificates therefore
cannot decide whether a pull request passes.

Tool installation requires HTTPS access to the integrity-locked npm and pinned
GitHub release artifacts. Runtime validation performs no authenticated or
mutating network operation.

## Advisory position on 2026-12-04

This development-tool update does not claim a clean npm audit. The lock graph has four `npm audit` reports from one advisory, which is `katex` with its three dependents, and all four are rated low. The previous graph had five reports from two advisories. These results are a dated snapshot, and no CI job re-runs `npm audit`.

- **Removed by this update:** `re2js` ([GHSA-gg6h-894w-4m9c](https://github.com/advisories/GHSA-gg6h-894w-4m9c), high), a quadratic-time denial of service. `markdownlint` 0.42.2 requires exactly `re2js` 2.9.1, and the patched range starts at 2.8.7. This closes [#209](https://github.com/flyingrobots/keep/issues/209).
- **Retained, rated low:** `katex` 0.16.47 ([GHSA-238p-pmpm-9mq7](https://github.com/advisories/GHSA-238p-pmpm-9mq7)), which `npm audit` also reports through `micromark-extension-math`, `markdownlint` and `markdownlint-cli2`. The advisory needs an already polluted prototype or influenced renderer options. Neither `markdownlint` 0.42.2 nor `markdownlint-cli2` 0.24.2 references `mathHtml` or `renderToString`. The load trace that showed `katex` imported on every run was taken on 0.24.0 and was not repeated. No issue tracks it.

### What changed in the lock graph

Six packages move: `markdownlint-cli2` 0.24.0 to 0.24.2, `markdownlint` 0.42.0 to 0.42.2, `re2js` 2.8.6 to 2.9.1, `js-yaml` 5.4.3 to 5.5.0, `ansi-regex` 6.4.0 to 6.6.0, and `argparse` 2.0.1 to 3.0.4. One record goes away: `markdown-it` and `js-yaml` now share the top-level `argparse`, so the copy nested under `markdown-it` is removed. The other packages keep their versions, including `markdown-it` 15.0.3, `smol-toml` 1.9.1 and `katex` 0.16.47.

The [Node toolchain contract](../../xtask/src/documentation_integrity/node_toolchain.rs) still refuses npm `overrides`, so every version in the graph is the one its dependent asks for.

### Rule behavior

The rule files of `markdownlint` 0.42.1 and 0.42.2 were not reviewed one by one. All 171 tracked Markdown files pass under 0.24.2, which shows only that nothing fails. The MD011 narrowing accepted with 0.42.0 remains. A trial under 0.42.2 reports a plain reversed link, but still reports neither a reversed link inside an HTML block nor the second link in `(a)[b](c)[d]`.

## Alternatives rejected

- Mutable action tags or unversioned package installs do not provide a stable
  reviewed tool boundary.
- Online external-link validation makes required pull-request CI depend on
  systems outside Keep's authority.
- Scanning every filesystem Markdown path admits ignored and generated state.
- Staying on `markdownlint-cli2` 0.23.3 was viable on security grounds, because its
  `markdown-it` advisories are not on Keep's path. It was rejected to stay on a
  current release and clear those audit reports. npm `overrides` are refused by
  the toolchain contract.
- Reimplementing Markdown, GitHub anchor, and workflow parsers locally would
  add a larger and less reviewed parser surface.

## Failure and recovery

The documentation job has read-only repository permissions and disables
checkout credential persistence. It writes tools only beneath
`RUNNER_TEMP`. A failed or interrupted installation leaves no authoritative
state and requires no recovery; a subsequent job starts from a fresh runner.
The Rust workflow contract requires the exact top-level `contents: read`
permission mapping and refuses `write-all`, write authority, additional scopes,
or omitted permissions before admitting any documentation step.
The job invokes `cargo xtask documentation-refusal-check` after installing the
pinned tools. That named Rust command directly executes the broken-fragment and
invalid-workflow scenarios and requires their exact tool refusals; it does not
depend on a libtest substring filter or accept a zero-test run.

## Review triggers

Repeat this admission review when any of these changes:

- Node.js, `markdownlint-cli2`, `lychee`, or `actionlint` version;
- archive URL, checksum, or npm lock graph;
- npm dependency override;
- Markdown or workflow input boundary;
- `actionlint` auxiliary linter policy;
- link checking gains network access;
- job permissions or credential handling;
- a tool crosses into production code, a public API, or a durable format.
