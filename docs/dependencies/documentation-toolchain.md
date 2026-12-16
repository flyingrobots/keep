# Documentation Validation Toolchain

## Purpose

Keep uses four development-only tools and one adapter to enforce deterministic documentation,
schema and GitHub Actions facts:

- `markdownlint-cli2` 0.24.2 validates Markdown structure;
- `lychee` 0.21.0 validates local links and fragments with network access
  disabled;
- `actionlint` 1.7.12 validates GitHub Actions syntax and expressions;
- `ajv` 8.20.0, through the adapter `scripts/documentation-tools/keep-witness-schema.mjs`, validates the Architecture Witness fixtures against the record's JSON Schema, Draft 2020-12, in strict mode.

These tools execute only in contributor environments and the unprivileged,
read-only `documentation` CI job. They do not enter the Rust dependency graph,
production binaries, public APIs, durable formats, or content identity.

## Admission boundary

The CI job pins Node.js 24.18.0 and installs exact tool releases. The committed
`scripts/documentation-tools/package-lock.json` pins every Markdownlint
transitive archive and Subresource Integrity digest. The installer uses
`npm ci` with lifecycle scripts disabled and refuses lockfile drift.
`markdownlint-cli2` 0.24.2 admits `js-yaml` 5.5.0, `smol-toml` 1.9.1 and `markdown-it` 15.0.3. The production documentation command supplies explicit Git-selected paths with `--no-globs`; its bounded runner reports tool failure rather than admitting failed validation.

`ajv` 8.20.0 is pinned exactly as a direct dependency in `scripts/documentation-tools/package.json`. The Rust boundary requires that version in the manifest and the lock, and refuses a lock that holds any second `ajv`, nested anywhere, so Node always resolves the pinned validator. `ajv` and its four dependencies (`fast-deep-equal`, `fast-uri`, `json-schema-traverse` and `require-from-string`) add five packages, all under MIT or BSD-3-Clause licences; the lock holds 93 packages.

### The witness schema adapter

Keep is a pure Rust project, with one narrow exception that [AGENTS.md](../../AGENTS.md) states: JavaScript is permitted solely as documentation-tooling glue under `scripts/documentation-tools/`, wiring a pinned tool to files, with no application logic, no policy implementation and no custom schema validation. `scripts/documentation-tools/keep-witness-schema.mjs` is the only such file. It compiles the schema once with Ajv's Draft 2020-12 class in strict mode, with `coerceTypes`, `useDefaults` and `removeAdditional` off so Ajv never changes the data, validates each fixture it is given, and prints one line per fixture, `{"path":"<fixture>","valid":true}` or `false`, in order, with Ajv's errors on stderr. Its exit code is 0 when every fixture is valid, 1 when at least one is invalid, 2 when the schema does not compile, and 3 for any other failure: bad arguments, an unreadable file, bytes that are not UTF-8, text that is not JSON, or an installed copy that differs from the repository's. `--version` prints `keep-witness-schema 1 (ajv <version>)`, the `ajv` version read from the installed package, and the Rust boundary admits only `keep-witness-schema 1 (ajv 8.20.0)`.

`scripts/install_documentation_tools.sh` installs the adapter into the npm prefix, next to the `node_modules` it resolves `ajv` from, and links it into the tool `bin` directory as `keep-witness-schema`. The adapter compares its own bytes with the repository snapshot's copy before validating and refuses with exit code 3 if they differ, so a stale installation cannot run. The check runs `keep-witness-schema docs/formats/architecture-witness/keep.architecture.witness.schema.json <fixture>...` once, from the repository snapshot, over every listed fixture. Rust judges the answer: exit code 2 is a compilation failure and exit code 3, any other code or a signal is an infrastructure failure, so neither can count as a rejection; under exit code 0 or 1 the report must name every listed fixture once, in order, byte for byte, and agree with the exit code, and each fixture's verdict must be the listed one. The fixture lists are in `xtask/src/documentation_integrity/execution/witness_schema.rs`; a test requires them to equal the committed fixture files.

The adapter replaced `@jirutka/ajv-cli` 6.0.0, a command-line wrapper over the same `ajv`, so that no third-party code sits between Keep and the validator and the exit codes separate a rejection from a schema that does not compile (the wrapper exits with code 1 for both). `ajv-cli` 5.0.0, which the fork replaced, is unmaintained and its lock graph would add `fast-json-patch` 2.x ([GHSA-8gh8-hqwg-xf34](https://github.com/advisories/GHSA-8gh8-hqwg-xf34), high).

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

- Node.js, `markdownlint-cli2`, `lychee`, `actionlint`, or `ajv` version;
- the witness schema adapter or its exit-code and report contract;
- archive URL, checksum, or npm lock graph;
- npm dependency override;
- Markdown or workflow input boundary;
- `actionlint` auxiliary linter policy;
- link checking gains network access;
- job permissions or credential handling;
- a tool crosses into production code, a public API, or a durable format.
