# Finding: `cargo-fuzz` in CI and the Rustix extended-attribute advisory

- Status: Finding recorded; no change to the installed tool
- Dated: 2026-12-05
- Describes: `cargo-fuzz` 0.13.2 as pinned in [the fuzz campaign policy](../../fuzz/campaign.env), and CI run 47488704613 on `main` at commit `982da5633c73b3160cbb40a95c9c0d4570d74817`
- Owner: Keep repository verification
- Issue: #242

## Answer

The `cargo-fuzz` that CI installs compiles Rustix 1.1.4, which is inside the range that [GHSA-jh2m-fhpj-3vr7](https://github.com/bytecodealliance/rustix/security/advisories/GHSA-jh2m-fhpj-3vr7) names as affected. No crate in that tool's build calls any of the six affected functions, so the defect is not reachable in the installed tool. The version stays unpatched because no `cargo-fuzz` release with a patched lockfile exists: 0.13.2 is the newest release on crates.io on the date above.

The fuzz targets themselves are not part of this question. They build from Keep's fuzz lockfile, which resolves Rustix 1.1.6.

## The advisory

Read with `gh api repos/bytecodealliance/rustix/security-advisories/GHSA-jh2m-fhpj-3vr7`. The global endpoint `gh api /advisories/GHSA-jh2m-fhpj-3vr7` returned 404, so the repository advisory is the source.

- **Severity:** high. Weakness: CWE-119. Published 2026-10-27. No CVE identifier.
- **Affected range:** `>= 1.0.0, <= 1.1.5`.
- **Patched versions:** the advisory's field is empty. The advisory does not say which release fixes the defect.
- **Affected functions:** `getxattr`, `lgetxattr`, `fgetxattr`, `listxattr`, `llistxattr` and `flistxattr` in `src/fs/xattr.rs`, named in the description. The advisory's `vulnerable_functions` field is empty.
- **Defect:** each wrapper passes the kernel's returned count to `Buffer::assume_init`. A zero-size buffer makes the kernel answer a size query and write nothing, so a positive count marks bytes as initialized that are not. Through the safe `spare_capacity` buffer this sets a `Vec` length beyond its capacity.

Because the advisory names no patched release, the fix in 1.1.6 was checked in the source. A `diff` of `src/fs/xattr.rs` between the crates.io packages of 1.1.4 and 1.1.6 shows that 1.1.6 adds a zero-extent guard before `assume_init` in each of the six wrappers, and adds separate `*_query` functions for the size query. In 1.1.4 all six call `assume_init(len)` without a guard.

## What CI installs, and from where

The `fuzz-smoke` job in `.github/workflows/ci.yml` and the scheduled campaign in `.github/workflows/fuzz-scheduled.yml` run the same command:

```bash
cargo install cargo-fuzz --version "$CARGO_FUZZ_VERSION" --locked
```

`CARGO_FUZZ_VERSION` is `0.13.2`, loaded from `fuzz/campaign.env` by `cargo xtask fuzz github-env`. The job does not use `taiki-e/install-action`, `cargo-binstall` or any prebuilt binary. Cargo downloads the `cargo-fuzz` package from crates.io and compiles it on the runner, and `--locked` makes it use the `Cargo.lock` inside that package. The Rustix version is therefore a property of the published package, not an assumption about how someone else built a binary.

## The Rustix version, and how it was found

Two independent observations agree on Rustix 1.1.4.

**The published lockfile.** The package was downloaded from crates.io and unpacked without building it:

```bash
curl -sSL -o cargo-fuzz-0.13.2.crate https://static.crates.io/crates/cargo-fuzz/cargo-fuzz-0.13.2.crate
shasum -a 256 cargo-fuzz-0.13.2.crate
mkdir src
tar -xzf cargo-fuzz-0.13.2.crate -C src
grep -n -A3 'name = "rustix"' src/cargo-fuzz-0.13.2/Cargo.lock
```

The SHA-256 was `5acfd01930e49823e58c30dd8012d3338a620377d7c7d4cc140ca4b2169400e2`, equal to the `cksum` the crates.io index holds for 0.13.2. The lockfile entry was:

```text
550:name = "rustix"
551-version = "1.1.4"
552-source = "registry+https://github.com/rust-lang/crates.io-index"
553-checksum = "b6fe4565b9518b83ef4f91bb47ce29620ca828bd32cb7e408f0062e9930ba190"
```

**The CI log.** The `Runtime fuzz smoke` job log of run 47488704613 (job 145576248235) was read with `gh run view 47488704613 --job 145576248235 --log`. In the `Install pinned fuzz runner` step it shows, abridged to the relevant lines and with timestamps removed:

```text
  Downloaded cargo-fuzz v0.13.2
  Installing cargo-fuzz v0.13.2
  Downloaded tempfile v3.27.0
  Downloaded rustix v1.1.4
   Compiling rustix v1.1.4
   Compiling tempfile v3.27.0
   Compiling cargo-fuzz v0.13.2
   Installed package `cargo-fuzz v0.13.2` (executable `cargo-fuzz`)
```

The later `Build every fuzz target` step of the same job shows `Compiling rustix v1.1.6`, which is Keep's fuzz lockfile and a separate build.

## Whether the affected functions are reachable

They are not called by any crate in the tool's build. The checks, each on crates.io package sources unpacked beside the lockfile:

1. **Who can call Rustix.** A crate can use Rustix only if it depends on it. In the 101-package lockfile, exactly one package lists `rustix` as a dependency: `tempfile` 3.27.0. The lockfile holds no package with `xattr` in its name.

   ```bash
   awk '/^name = /{n=$3} /^ "rustix/{print n}' src/cargo-fuzz-0.13.2/Cargo.lock
   ```

   ```text
   "tempfile"
   ```

2. **What `tempfile` calls.** `grep -rn -i xattr` over the whole `tempfile` 3.27.0 package, tests and documentation included, returned no match. Its only Rustix uses are in `src/file/imp/unix.rs`: `rename`, `unlink`, `fstat`, `renameat_with`, and the types `OFlags`, `RenameFlags`, `CWD` and `Errno`. The package's SHA-256 matched the lockfile checksum.
3. **What `cargo-fuzz` calls.** `grep -rn -i 'xattr\|rustix'` over `src/` of `cargo-fuzz` 0.13.2 returned no match, and `xattr` matched nothing in the whole package. It uses `tempfile` for `NamedTempFile::new`, `TempDir::new_in` and `tempdir`.
4. **Whether Rustix calls them itself.** In Rustix 1.1.4, a search for the six names outside `src/fs/xattr.rs` and `src/backend/` returned no match, so no other Rustix function reaches the affected wrappers. The package's SHA-256 matched the lockfile checksum.

Checks 1, 2 and 4 together support the stronger claim, "not reachable through its dependencies", and not only "not called by `cargo-fuzz`'s own code": the single crate that can name Rustix does not call the wrappers, and Rustix does not call them internally.

`tempfile` enables Rustix's `fs` feature, so the six wrappers are compiled as part of the library. Each is generic over its buffer type, and nothing instantiates them. This last point is an inference from the source, not an observation of the binary.

## What was not verified

- The installed binary was not inspected. No symbol listing or disassembly confirms the absence of the wrappers; the conclusion rests on source and lockfile.
- The sources of the other 98 packages were not searched. The argument for them is the dependency list in the lockfile, not a reading of their code.
- The `cargo-fuzz` package was not compared with its repository tag. CI builds the crates.io package, so the package is the relevant subject.
- Only one CI run was read. The scheduled workflow's log was not read; it runs the same command with the same pin.
- Whether Rustix 1.1.6 fixes every instance of the defect was checked only by reading the diff of `src/fs/xattr.rs`. No test was run against either version.
- Nothing was built or run for this finding.
- A developer who follows `CONTRIBUTING.md` installs the same package on another platform. The lockfile and the source searches apply there too, but no such install was observed.

## Decision

Keep the current install. The affected code is not reachable in the tool, and no patched release of `cargo-fuzz` exists to move to.

Two alternatives were rejected:

- **Drop `--locked`** so Cargo resolves Rustix 1.1.6. This removes an unreachable defect and gives up the fixed tool graph that [the fuzz dependency admission](libfuzzer-sys-0.4.13.md) relies on; every run could then resolve different versions of 100 packages.
- **Install a prebuilt `cargo-fuzz`.** A binary's dependency versions cannot be read from this repository, which is a weaker position than the current one.

The installed version is still inside the advisory's affected range. Moving `cargo-fuzz` to a release whose published lockfile resolves Rustix 1.1.6 or later is owned by [issue #247](https://github.com/flyingrobots/keep/issues/247), which is blocked until upstream publishes such a release. This record does not change the pin.

## Review triggers

Repeat this check when any of these changes:

- `CARGO_FUZZ_VERSION` in `fuzz/campaign.env`, or the install command in either fuzz workflow;
- a new `cargo-fuzz` release appears on crates.io: read its lockfile for the Rustix version;
- the advisory's affected range or function list is revised.
