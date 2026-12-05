# Resource-profile launcher

This page owns the decision for how declared tests run under an enforced resource profile. It is repository tooling. It establishes no Keep storage, identity or durability claim.

## Decision

`cargo xtask documentation-policy-profile` launches each declared test as its own child process and enforces four controls on it:

- **Deadline.** `bounded_process::capture` bounds the whole child and its output. On expiry it kills the child's process group and reaps the child.
- **Owned scratch state.** The launcher creates one empty directory per test, passes it as `TMPDIR`, and removes it afterwards.
- **Cleared environment.** The child sees `LC_ALL=C`, the caller's `PATH`, `TMPDIR` and the marker `KEEP_RESOURCE_PROFILE=1`, and nothing else.
- **Address-space ceiling, on Linux.** A stage process lowers its own soft and hard `RLIMIT_AS` with the safe `rustix::process::setrlimit` and then replaces itself with the test executable.

Where a declared ceiling cannot be applied, the launcher refuses with `CeilingNotEnforceable` before it starts anything. It never runs a test under a ceiling it only claims.

## Why a stage process

The limit has to be in force before the test executable runs its first instruction. A limit set on a running child races with the child's allocations.

The standard library can run code between `fork` and `exec` only through `CommandExt::pre_exec`, which is `unsafe`. The stage avoids that. The launcher spawns `xtask __resource-profile-stage CEILING PROGRAM ARGS`. That process holds nothing of the test, so it can lower its own limit with safe code and then call the safe `CommandExt::exec`. The hard limit cannot be raised again without privilege, so the test and every descendant inherit it.

## Why macOS refuses

On macOS, `setrlimit` returns `EINVAL` when the address-space, data or resident-set limit is lowered. A declared ceiling would be unenforced there, so the launcher refuses on every platform except Linux. `xtask` tests run in hosted CI only on Linux, so the enforced path is the one CI uses.

## How an exceeded ceiling is recognised

The operating system does not report "limit exceeded". It refuses the allocation, and the Rust runtime then prints `memory allocation of N bytes failed` and aborts. The launcher reports `MemoryCeilingExceeded` when a ceiling is declared, the child died by signal, and its standard error carries that runtime line.

A test that handles the refused allocation itself, or that fails to start a thread under the ceiling, is reported as an ordinary `TestFailed` with its output. That diagnostic does not name the ceiling.

## Declared set

`declared_documentation_tests.rs` names every test under `documentation_integrity` in the `xtask` unit-test executable, each as small or medium. The runner lists the built executable and refuses when the list and the declaration disagree. A new test therefore fails the profile until someone declares its class, and a renamed test cannot pass by selecting nothing. The launcher also requires libtest's own `test NAME ... ok` line before it admits a test.

A test is medium when it writes scratch files or runs a local child process, and small otherwise. Both classes get all four controls. The small class also promises no filesystem, process, thread or network use. Nothing enforces that promise yet.

## Alternatives rejected

- **`pre_exec`.** Needs `unsafe`, which `AGENTS.md` admits only in a dedicated crate with measured necessity. The stage needs none.
- **`prlimit` on the running child.** Safe in `rustix`, but it applies the limit after the child has started, which is the failure mode this control exists to prevent.
- **A shell stage using `ulimit -v`.** Adds a host-shell dependency and a quoting boundary for no gain over the existing `rustix` feature.
- **Running the whole executable under one limit.** One test could then consume another's budget, and a hang would not name its test.
- **Selecting tests by module prefix alone.** An undeclared new test would silently inherit a class nobody reviewed.

## Remaining gaps

- Network restriction, and small-class denial of filesystem, process and thread use, are not enforced. flyingrobots/keep#238 owns that decision.
- No memory ceiling exists on macOS.
- A descendant that leaves its process group, or that closes its inherited output streams and outlives a passing test, is not terminated. A descendant that keeps an inherited stream open holds the launch until the deadline, which then kills the group. Killing the group after a passing test was rejected for now: by then the group leader is reaped, so its identifier is no longer provably the same group. Closing this needs the kill to happen before the reap, inside `bounded_process`.
- The ceilings are generous round numbers, not derived from a measured peak. `docs/testing/enforcement.md` records this as an accepted deviation that expires on 2027-01-15; flyingrobots/keep#243 owns the measurement.
- The ceiling is per process, not per process tree, and only `TMPDIR` is owned scratch: the working directory stays inside the checkout.
- Only the debug test executable is profiled.
- The launcher starts the stage by the path of the running `xtask` executable. If another build replaces that file during a run, the stage is the replacement. Do not rebuild `xtask` into the same target directory while the profile runs.
