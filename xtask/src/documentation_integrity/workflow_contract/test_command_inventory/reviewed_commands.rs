//! This module owns the reviewed inventory rows: each `cargo` command of the
//! pre-split workflow with its profile and filesystem.
//!
//! The pre-split workflow is the committed `ci.yml` at main
//! `7495d7a0747b51a2d1ae1dc3b3ec2fb7011007f3`, kept as the fixture
//! `pre_split_ci.yml`; a law proves this table lists exactly its commands.

/// The Cargo build profile a reviewed command compiles and runs its code in.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in super::super) enum CargoProfile {
    /// Cargo's `dev` or `test` profile: debug assertions and overflow checks on.
    Development,
    /// Cargo's `release` profile, selected by `--release` or `--profile release`.
    Release,
    /// The invoked tool chooses its own profile, or compiles nothing of Keep:
    /// `cargo fmt`, `cargo install`, `cargo deny`, `cargo audit` and the fuzz
    /// runner.
    ToolSelected,
}

impl CargoProfile {
    /// The diagnostic name of the profile.
    pub(in super::super) const fn label(self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Release => "release",
            Self::ToolSelected => "tool-selected",
        }
    }
}

/// The runner and filesystem a reviewed command runs on.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in super::super) enum Filesystem {
    /// The `ubuntu-latest` runner's own filesystem.
    LinuxRunner,
    /// The `macos-15` runner after the admitted scratch directory is selected,
    /// with no scratch-root selection.
    MacosRunner,
    /// The `macos-15` runner's default APFS volume, selected as the scratch
    /// root and expected APFS variant before the command runs.
    DefaultApfs,
    /// The case-sensitive APFS image mounted earlier in the same job, which the
    /// command names as its scratch location.
    CaseSensitiveApfs,
    /// Any other runner, or a macOS command whose selections are missing.
    Unreviewed,
}

impl Filesystem {
    /// The diagnostic name of the filesystem.
    pub(in super::super) const fn label(self) -> &'static str {
        match self {
            Self::LinuxRunner => "the ubuntu-latest runner",
            Self::MacosRunner => "the macos-15 runner",
            Self::DefaultApfs => "default APFS on macos-15",
            Self::CaseSensitiveApfs => "case-sensitive APFS on macos-15",
            Self::Unreviewed => "an unreviewed runner or filesystem",
        }
    }
}

/// One reviewed command and where and how it must run.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in super::super) struct ReviewedCommand {
    /// The exact run body, without trailing newlines.
    pub(in super::super) command: &'static str,
    /// The profile the command builds and runs in.
    pub(in super::super) profile: CargoProfile,
    /// The runner and filesystem it runs on.
    pub(in super::super) filesystem: Filesystem,
}

const fn row(
    command: &'static str,
    profile: CargoProfile,
    filesystem: Filesystem,
) -> ReviewedCommand {
    ReviewedCommand {
        command,
        profile,
        filesystem,
    }
}

use CargoProfile::{Development, Release, ToolSelected};
use Filesystem::{CaseSensitiveApfs, DefaultApfs, LinuxRunner, MacosRunner};

/// Every `cargo` command of the pre-split workflow.
pub(in super::super) const REVIEWED_COMMANDS: &[ReviewedCommand] = &[
    row(
        "cargo xtask golden-file-worldline-check",
        Development,
        LinuxRunner,
    ),
    row(
        "cargo xtask durability-crash-matrix",
        Development,
        LinuxRunner,
    ),
    row(
        "cargo run --quiet --release --locked --package xtask -- durability-crash-matrix",
        Release,
        LinuxRunner,
    ),
    row("cargo xtask conformance-check", Development, LinuxRunner),
    row(
        "cargo xtask source-structure-check",
        Development,
        LinuxRunner,
    ),
    row("cargo fmt --all --check", ToolSelected, LinuxRunner),
    row(
        "cargo check --workspace --all-targets --all-features --locked",
        Development,
        LinuxRunner,
    ),
    row(
        "cargo check --workspace --all-targets --no-default-features --locked",
        Development,
        LinuxRunner,
    ),
    row(
        "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
        Development,
        LinuxRunner,
    ),
    row(
        "cargo clippy --workspace --all-targets --no-default-features --locked -- -D warnings",
        Development,
        LinuxRunner,
    ),
    row(
        "cargo test --workspace --all-features --locked",
        Development,
        LinuxRunner,
    ),
    row(
        concat!(
            "cargo test --workspace --release --locked --features keep/adapter-conformance,",
            "keep/repository-tasks,keep-benchmark/transfer-sample-fuzz,",
            "xtask/architecture-witness-fuzz,xtask/benchmark-report-fuzz,",
            "xtask/golden-protocol-fuzz,xtask/repository-json-fuzz,xtask/repository-tasks",
        ),
        Release,
        LinuxRunner,
    ),
    row(
        "cargo test --workspace --doc --locked",
        Development,
        LinuxRunner,
    ),
    row(
        "cargo xtask documentation-policy-profile",
        Development,
        LinuxRunner,
    ),
    row(
        "cargo doc --workspace --no-deps --locked",
        Development,
        LinuxRunner,
    ),
    row(
        "cargo +1.96.0 check --workspace --all-targets --all-features --locked",
        Development,
        LinuxRunner,
    ),
    row(
        concat!(
            "cargo fmt --manifest-path fuzz/Cargo.toml --all --check\n",
            "cargo check --manifest-path fuzz/Cargo.toml --bins --locked\n",
            "cargo clippy --manifest-path fuzz/Cargo.toml --bins --locked -- -D warnings",
        ),
        Development,
        LinuxRunner,
    ),
    row(
        "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
        Development,
        MacosRunner,
    ),
    row(
        "cargo run --quiet --locked --package xtask -- durability-crash-matrix",
        Development,
        DefaultApfs,
    ),
    row(
        "cargo run --quiet --profile release --locked --package xtask -- durability-crash-matrix",
        Release,
        DefaultApfs,
    ),
    row(
        "cargo test --all-features --locked",
        Development,
        DefaultApfs,
    ),
    row(
        "cargo test --release --locked --features adapter-conformance,repository-tasks",
        Release,
        DefaultApfs,
    ),
    row(
        concat!(
            "KEEP_TEST_SCRATCH_ROOT=\"$RUNNER_TEMP/keep-cs\" ",
            "KEEP_TEST_EXPECT_APFS_VARIANT=case-sensitive cargo test --all-features --locked",
        ),
        Development,
        CaseSensitiveApfs,
    ),
    row(
        concat!(
            "hdiutil create -size 16m -type SPARSE -fs APFS -volname keep-occupier ",
            "\"$RUNNER_TEMP/keep-occupier.sparseimage\"\n",
            "mkdir \"$RUNNER_TEMP/keep-occupier\"\n",
            "KEEP_TEST_SCRATCH_ROOT=\"$RUNNER_TEMP/keep-cs\" \\\n",
            "KEEP_TEST_REATTACH_IMAGE=\"$RUNNER_TEMP/keep-cs.sparseimage\" \\\n",
            "KEEP_TEST_REATTACH_MOUNT=\"$RUNNER_TEMP/keep-cs\" \\\n",
            "KEEP_TEST_REATTACH_OCCUPIER=\"$RUNNER_TEMP/keep-occupier.sparseimage\" \\\n",
            "KEEP_TEST_REATTACH_OCCUPIER_MOUNT=\"$RUNNER_TEMP/keep-occupier\" \\\n",
            "cargo test --all-features --locked --test darwin_volume_reattach",
        ),
        Development,
        CaseSensitiveApfs,
    ),
    row(
        concat!(
            "TMPDIR=\"$RUNNER_TEMP/keep-cs/\" ",
            "cargo run --quiet --locked --package xtask -- durability-crash-matrix",
        ),
        Development,
        CaseSensitiveApfs,
    ),
    row(
        "cargo xtask documentation-refusal-check",
        Development,
        LinuxRunner,
    ),
    row(
        "cargo xtask documentation-integrity-check",
        Development,
        LinuxRunner,
    ),
    row(
        "cargo test --locked --package xtask fuzz_campaign",
        Development,
        LinuxRunner,
    ),
    row(
        "cargo xtask fuzz github-env --profile smoke \\\n  >> \"$GITHUB_ENV\"",
        Development,
        LinuxRunner,
    ),
    row(
        "cargo install cargo-fuzz --version \"$CARGO_FUZZ_VERSION\" --locked",
        ToolSelected,
        LinuxRunner,
    ),
    row("cargo xtask prepare-fuzz-corpus", Development, LinuxRunner),
    row(
        "cargo xtask fuzz build --profile smoke",
        ToolSelected,
        LinuxRunner,
    ),
    row(
        "cargo xtask fuzz run --profile smoke",
        ToolSelected,
        LinuxRunner,
    ),
    row("cargo deny --workspace check", ToolSelected, LinuxRunner),
    row(
        "cargo deny --manifest-path fuzz/Cargo.toml check --config ../deny.toml",
        ToolSelected,
        LinuxRunner,
    ),
    row("cargo audit", ToolSelected, LinuxRunner),
    row(
        "cargo audit --file fuzz/Cargo.lock",
        ToolSelected,
        LinuxRunner,
    ),
    row(
        "cargo test --release --locked --features large-input-lane --test large_input_lane --no-run",
        Release,
        LinuxRunner,
    ),
];

/// Reviewed commands that the workflow gained after the split.
///
/// Each runs on the `ubuntu-latest` runner and provisions its own filesystem.
/// `--required` makes a kind the runner cannot provide fail the job, and `--uses`
/// makes a campaign fail that did not use the scratch root it is there for. The
/// real-mount laws pass `--required` themselves.
pub(in super::super) const ADDED_COMMANDS: &[ReviewedCommand] = &[
    row(
        concat!(
            "cargo test --locked --package xtask --bin xtask ",
            "filesystem_campaign::real_mount_tests -- --ignored --test-threads=1",
        ),
        Development,
        LinuxRunner,
    ),
    row(
        concat!(
            "cargo xtask filesystem-campaign ext4 --required --uses TMPDIR -- ",
            "cargo xtask durability-crash-matrix",
        ),
        Development,
        LinuxRunner,
    ),
    row(
        concat!(
            "cargo xtask filesystem-campaign ext4 --required --uses KEEP_TEST_SCRATCH_ROOT -- ",
            "cargo test --locked --all-features --test catalog_writer",
        ),
        Development,
        LinuxRunner,
    ),
    row(
        concat!(
            "cargo xtask filesystem-campaign ext4 --required ",
            "--uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features ",
            "--test linux_filesystem_admission -- --ignored --exact --nocapture ",
            "suite::a_supported_filesystem_is_admitted_on_every_route",
        ),
        Development,
        LinuxRunner,
    ),
    row(
        concat!(
            "cargo xtask filesystem-campaign ext4 --required ",
            "--uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features ",
            "--test linux_filesystem_admission -- --ignored --exact --nocapture ",
            "suite::a_store_in_directories_from_before_an_upgrade_is_refused_until_copied_or_flagged",
        ),
        Development,
        LinuxRunner,
    ),
    row(
        concat!(
            "cargo xtask filesystem-campaign ext4 --required ",
            "--uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features ",
            "--test linux_filesystem_admission -- --ignored --exact --nocapture ",
            "suite::a_namespace_directory_without_extents_closes_no_route",
        ),
        Development,
        LinuxRunner,
    ),
    row(
        concat!(
            "cargo xtask filesystem-campaign ext4-with-inline-data --required ",
            "--uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features ",
            "--test linux_filesystem_admission -- --ignored --exact --nocapture ",
            "suite::a_filesystem_with_inline_data_gets_no_store_that_no_route_opens",
        ),
        Development,
        LinuxRunner,
    ),
    row(
        concat!(
            "cargo xtask filesystem-campaign ext2 --required ",
            "--uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features ",
            "--test linux_filesystem_admission -- --ignored --exact --nocapture ",
            "suite::an_ext_filesystem_other_than_the_ext4_profile_is_refused_on_every_route",
        ),
        Development,
        LinuxRunner,
    ),
    row(
        concat!(
            "cargo xtask filesystem-campaign ext2-as-ext4 --required ",
            "--uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features ",
            "--test linux_filesystem_admission -- --ignored --exact --nocapture ",
            "suite::an_ext_filesystem_other_than_the_ext4_profile_is_refused_on_every_route",
        ),
        Development,
        LinuxRunner,
    ),
    row(
        concat!(
            "cargo xtask filesystem-campaign ext2-with-extents --required ",
            "--uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features ",
            "--test linux_filesystem_admission -- --ignored --exact --nocapture ",
            "suite::an_ext_filesystem_other_than_the_ext4_profile_is_refused_on_every_route",
        ),
        Development,
        LinuxRunner,
    ),
    row(
        concat!(
            "cargo xtask filesystem-campaign ext3 --required ",
            "--uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features ",
            "--test linux_filesystem_admission -- --ignored --exact --nocapture ",
            "suite::an_ext_filesystem_other_than_the_ext4_profile_is_refused_on_every_route",
        ),
        Development,
        LinuxRunner,
    ),
    row(
        concat!(
            "cargo xtask filesystem-campaign ext3-as-ext4 --required ",
            "--uses KEEP_TEST_SCRATCH_ROOT -- cargo test --locked --all-features ",
            "--test linux_filesystem_admission -- --ignored --exact --nocapture ",
            "suite::an_ext_filesystem_other_than_the_ext4_profile_is_refused_on_every_route",
        ),
        Development,
        LinuxRunner,
    ),
    row(
        "cargo xtask filesystem-campaign btrfs --required",
        Development,
        LinuxRunner,
    ),
];
