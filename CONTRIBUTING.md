# Contributing to Keep

Keep is foundational storage infrastructure. Contributions must preserve its
core law:

> For a given content identity, Keep must return exactly the bytes named by
> that identity—or refuse.

## Before changing code

Read:

1. [AGENTS.md](AGENTS.md);
2. the normative [Keep Rust Engineering Standard](docs/Rust%20Standards.md);
3. the binding [Keep Testing Standards](docs/Testing%20Standards.md) and their
   [enforcement profile](docs/testing/enforcement.md);
4. any ADR under [docs/adr/](docs/adr/), or colocated `rationale.md`,
   governing the affected identity, format, durability, recovery,
   concurrency, garbage-collection, encryption, or API boundary.

Record your decision before implementing a change to one of those
boundaries: as that concept's colocated `rationale.md` when the decision is
scoped to one format, invariant, or architecture page, or as a numbered ADR with a descriptive slug
under `docs/adr/` when it cuts across subsystems. State the decision, the
alternatives rejected, and why.

## Before changing documentation

Read the [Keep Documentation Standard](docs/Documentation%20Standards.md)
before creating documentation or substantially changing an existing page. It
does not require rewriting pages that are merely below the bar; apply it when
a change would otherwise add new documentation debt.

Documentation validation uses `markdownlint-cli2` 0.24.2, `lychee` 0.21.0,
`actionlint` 1.7.12, and `ajv` 8.20.0 for JSON Schema validation, run through the adapter `scripts/documentation-tools/keep-witness-schema.mjs`. That adapter is the one JavaScript file Keep permits: documentation-tooling glue under `scripts/documentation-tools/` that wires `ajv` to files, with no application logic, policy, or custom validation ([AGENTS.md](AGENTS.md), [toolchain page](docs/dependencies/documentation-toolchain.md#the-witness-schema-adapter)). Install those exact versions (the `npm ci` line installs both Node packages, and the `ln` line puts the adapter on the path as `keep-witness-schema`), then run the
repository-owned checks from the repository root:

```bash
npm ci --prefix scripts/documentation-tools --ignore-scripts --no-audit --no-fund
ln -sfn ../../keep-witness-schema.mjs scripts/documentation-tools/node_modules/.bin/keep-witness-schema
cargo install lychee --version 0.21.0 --locked
go install github.com/rhysd/actionlint/cmd/actionlint@v1.7.12
export PATH="$PWD/scripts/documentation-tools/node_modules/.bin:$PATH"
cargo xtask documentation-integrity-check
git diff --check
git diff --cached --check
```

The Rust checker admits tracked Markdown and workflows plus nonignored new
files, verifies the committed Node lock graph and Dependabot coverage, and
refuses any other tool version. Build products, generated Rustdoc, fuzz
artifacts, and other ignored files therefore cannot change the result. Link
validation checks local files and fragments with network access disabled;
external-site availability cannot change the result. The two Git commands
check unstaged and staged whitespace errors separately.

## Development checks

The minimum local checks are:

```bash
cargo fmt --all --check
cargo check --workspace --all-targets --all-features --locked
cargo check --workspace --all-targets --no-default-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo clippy --workspace --all-targets --no-default-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo test --workspace --all-features --release --locked
cargo test --workspace --doc --locked
cargo deny --workspace check
cargo audit
```

Runtime fuzzing reads its exact tool versions and resource bounds from
`fuzz/campaign.env`. Load that reviewed policy, then install the pinned tools
without changing the repository's stable default:

```bash
source fuzz/campaign.env
rustup toolchain install "$FUZZ_TOOLCHAIN" --profile minimal
cargo install cargo-fuzz --version "$CARGO_FUZZ_VERSION" --locked
```

Run the same bounded smoke campaign as CI:

```bash
cargo xtask prepare-fuzz-corpus
cargo xtask fuzz describe --profile smoke
cargo xtask fuzz run --profile smoke
```

The deterministic seeds make every parser success path and the registered CDC
boundary transitions reachable before mutation begins. The smoke profile
remains a startup and shallow-exploration gate, not evidence of exhaustive
coverage.

For the longer scheduled profile, run:

```bash
cargo xtask fuzz describe --profile scheduled
cargo xtask fuzz build --profile scheduled
cargo xtask fuzz run --profile scheduled
cargo xtask fuzz minimize --profile scheduled
```

The scheduled profile uses the same per-input bounds with a larger,
still-finite exploration budget. Preserve any input under `fuzz/artifacts/`
that finds a defect, minimize it, and add it as a permanent deterministic
regression test.

Every meaningful change also needs tests appropriate to its actual failure
modes. Round-trip tests alone are not sufficient for durable formats.

## Pull requests

Keep pull requests should be small and single-purpose. Every pull request must
describe:

- the problem;
- the invariant affected;
- the chosen approach;
- alternatives rejected;
- failure modes;
- tests added;
- benchmark impact;
- format and API compatibility;
- recovery implications;
- security implications.

Do not mix semantic changes with unrelated refactoring.

### Changelog

Write an optional `## Changelog` section, last in the pull request
description, as a paragraph or a list describing the user-visible change.
Leave it out when there is none; a missing or empty section adds no entry.

Never edit `CHANGELOG.md`. The `PR Changelog` check refuses a pull request
that changes it, and only the release command, `cargo xtask changelog
release`, writes it from the sections of the pull requests merged since the
last release. The release reads each description as it stands at release
time, so a section edited after the merge is the one that is released.
