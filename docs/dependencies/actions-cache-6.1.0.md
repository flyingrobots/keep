# Dependency Admission: actions/cache 6.1.0

- Status: Accepted for the Rust build cache of the CI jobs only
- Updated: 2026-12-16
- Owner: Keep repository verification
- Upstream: [actions/cache](https://github.com/actions/cache), MIT licence
- Pin: commit `55cc8345863c7cc4c66a329aec7e433d2d1c52a9`, the `v6.1.0` tag
- Enforced by: [the build-cache contract](../../xtask/src/documentation_integrity/workflow_contract/build_cache.rs), applied to the tool-install jobs by [the tool-install contract](../../xtask/src/documentation_integrity/workflow_contract/tool_install.rs)

## Admitted use

Every Rust job in [CI](../../.github/workflows/ci.yml) except `documentation`, `fuzz-smoke` and `dependency-policy` restores and saves one cache with this action. The cache holds the Cargo registry (`~/.cargo/registry/index/`, `~/.cargo/registry/cache/`, `~/.cargo/git/db/`) and the `target/` directory without its `incremental/` subdirectories. Before #460 every job compiled every dependency from source on every run.

The action does not enter the Rust dependency graph, a production binary, a public API, a durable format or a content identity. It runs on GitHub-hosted runners with the workflow's only grant, `contents: read`.

## Why it is needed

Most pull requests need several heads, and each head compiled the dependency graph once per job and profile. Issue #460 sets a ten-minute budget for the slowest required job. A cache is the only way to stop paying that compile cost on every head without changing what runs.

## Why the cache cannot change a verdict

- **Cargo still decides what to build.** Cargo fingerprints every compilation unit by its sources, features, profile, flags and toolchain, and rebuilds any unit whose fingerprint differs. A checkout gives every workspace file a new modification time, so Keep's own crates are rebuilt on every run; only unchanged dependencies are reused.
- **The key names everything that selects a dependency graph.** Each key is a job label, the runner OS and architecture, and `hashFiles('Cargo.lock', 'rust-toolchain.toml')`. The job label names the profile (`debug`, `release`), and the macOS case-sensitive job has its own label. There is no `restore-keys` fallback, so a changed lockfile or toolchain starts from an empty cache instead of restoring another graph's artifacts. This is the risk #460 names: a loose key could mask a lockfile change.
- **Entries are immutable.** The action saves only when the key missed, and never overwrites an existing entry.

The contract refuses a cache step with another pin, another field (such as `if`), another input (such as `restore-keys`), another path list, or a key without the runner and the lockfile and toolchain hash. The mutation laws are in `workflow_contract/tool_install_mutations/build_cache_step.rs`.

## Trust and exposure

The action runs JavaScript from the pinned commit on the runner, as `actions/checkout` already does. GitHub scopes caches by branch: a pull request can read caches saved by its own branch and by `main`, and `main` cannot read a cache saved by a pull request. A cache written by a pull request therefore cannot reach `main`'s runs.

A poisoned entry on `main` would need a workflow run on `main` that wrote altered artifacts under the reviewed key. Cargo would still rebuild Keep's crates from source; a poisoned dependency artifact is the remaining exposure. Removing the cache entries through the repository's Actions cache settings recovers from it, and the next run rebuilds from source.

## Limits

- The macOS jobs are not tool-install jobs, so the tool-install contract does not read them. Their cache steps are checked only by review. [The test-command inventory](../../xtask/src/documentation_integrity/workflow_contract/test_command_inventory.rs) still requires each reviewed command to run in an unconditional step.
- The repository's cache quota is shared by all entries. Each entry is a few hundred megabytes compressed. If eviction removes an entry, the job rebuilds from source: slower, never different.
- Measured savings and cold-cache times are recorded in the [enforcement profile](../testing/enforcement.md#ci-job-layout-and-budgets).

## Alternatives considered

- **`Swatinem/rust-cache`.** It prunes workspace artifacts and sets `CARGO_INCREMENTAL=0`, but it is a third-party action with a wider configuration surface and its own key derivation. `actions/cache` comes from the same publisher as the already admitted checkout action and its key is written out in the workflow, where the contract can read it.
- **`sccache` with a remote backend.** It needs credentials or a storage service; nothing here justifies a secret.
- **No cache.** Kept every compile on every head; that is the cost #460 removes.

## Review triggers

Repeat this review when the pin changes, when a cached path or the key shape changes, when a job adds a fallback key, or when a job starts caching a directory that holds executables it runs without Cargo rebuilding them.
