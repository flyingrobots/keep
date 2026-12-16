# Dependency Admission: toml 1.2.3

- Status: Accepted for dependency-policy contract tests only
- Date: 2026-12-16
- Owner: Keep repository verification
- Upstream: [toml-rs/toml](https://github.com/toml-rs/toml)

## Admitted use

Keep admits the exactly pinned `toml` 1.2.3 (`1.2.3+spec-1.1.0`) only as a dev-dependency of the `xtask` crate. Three test targets use it. The first, `xtask/tests/dependency_policy_contract.rs`, parses `deny.toml`, `Cargo.lock` and `fuzz/Cargo.lock` into `toml::Table` values. It then checks `bans.multiple-versions`, `bans.skip`, `licenses.unused-license-exception`, every `licenses.exceptions` entry, and every exception's `crate@version` against the locked packages (#424). A second test target, `xtask/tests/unsafe_admission_contract.rs`, parses each workspace and fuzz member manifest that `cargo metadata` names, plus the workspace root, into `toml::Table` values. It checks that only the two admitted unsafe crates leave the workspace lints and that every fuzz member forbids `unsafe_code` (#443). It adds no feature and no package. A third, `xtask/tests/release_feature_list_contract.rs` with `xtask/tests/large_input_lane_contract.rs`, parses the workspace member manifests the same way to read `package.name`, `workspace.members`, the `[features]` keys and the lane's `[[test]]` entry, so that the CI release test steps' explicit feature lists cannot drift from the declared features and the lane target stays behind its feature; line readers there missed `name=[]` written without spaces (#450).

The dependency is absent from Keep's published library graph, the `xtask` binary, the fuzz workspace, public API, identity preimages, durable formats and production behavior. Its types never leave the test target.

## Why it is required

`deny.toml` sets `unused-license-exception = "allow"`, so cargo-deny no longer reports an exception that matches nothing. The contract law restores that guarantee. It must read the policy as TOML values, because substring and line matching were shown to accept policy that cargo-deny reads differently:

- a skip named only in a trailing comment;
- a single-quoted stale exception;
- a stale exception sharing a line with another table.

Each case is now an inline calibration fixture. A hand-written TOML reader would have to reproduce string quoting, inline tables, arrays and comments. That is more code to audit than a pinned parser, and its correctness would itself need proof.

## Features and resolved graph

Default features are disabled. The target enables `std`, `parse` (the parser) and `serde` (which gates the `Table` and `Value` types); `display`, `preserve_order` and `fast_hash` stay off. The activated graph is:

- `toml` 1.2.3+spec-1.1.0;
- `toml_parser` 1.1.7+spec-1.1.0;
- `toml_datetime` 1.1.3+spec-1.1.0;
- `serde_spanned` 1.1.3;
- `winnow` 1.0.5;
- `serde_core`, already locked for `serde`.

`Cargo.lock` also records the inactive optional packages `indexmap` 2.15.0, `equivalent` 1.0.3 and `toml_writer` 1.2.0, which no enabled feature activates. No duplicate version enters the graph. `fuzz/Cargo.lock` is unchanged, because a path dependency's dev-dependencies are not resolved.

## Safety, licensing, and compatibility

`toml`, `toml_datetime` and `serde_spanned` declare `#![forbid(unsafe_code)]`. `toml_parser` forbids unsafe code unless its `unsafe` feature is enabled, and that feature is off. `winnow` contains unsafe code in its parser internals. Only this test binary links it.

`toml`, `toml_parser`, `toml_datetime` and `serde_spanned` declare `MIT OR Apache-2.0`; Keep selects Apache-2.0. `winnow` 1.0.5 declares `MIT` only. `deny.toml` holds no exception for it, because cargo-deny 0.18.9's licence check skips dev-only crates by default (`[licenses] include-dev` is false). Nothing Keep ships or builds outside this test contains it. If a non-dev path ever activates `winnow`, `cargo deny --workspace check` fails on its licence. That failure is the reopen trigger, not something to work around.

The packages declare Rust 1.85 (`winnow`: 1.65), below Keep's pinned Rust 1.96.0. The version floor is compatibility metadata, not execution evidence.

## Alternatives rejected

- **Line or substring matching:** shown above to accept evasions.
- **Stripping comments by hand:** this still misreads quoting and inline-table layout.
- **`toml_edit`:** a larger graph, and the format-preserving editing it adds is not needed.
- **A fuzz-specific `deny.toml`:** this would keep cargo-deny's stale-exception warning. It is rejected in #427 because two copies of the policy could drift.

## Maintenance and exit

Keep can remove the dependency by deleting the parsed-policy laws, at the cost of losing stale-exception and evasion detection. A future cargo-deny that scopes `unused-license-exception` per workspace or per exception would let the policy restore cargo-deny's own warning instead.

Reopen this admission if its version, features, resolved graph, licence, or dev-only boundary changes.
