//! This module owns the CI tool-install contract fixture and admission laws.

use super::super::tool_install::admit;
use super::super::{CI_PATH, DocumentationError};

mod action_pins_and_tool_inputs;
mod b3sum_release_install;
mod build_cache_step;
mod install_steps;
mod job_shape;
mod reviewed_job_keys;

const COMMITTED_WORKFLOW: &str = include_str!("../../../../.github/workflows/ci.yml");
const CHECKOUT_ACTION: &str = "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1";
const INSTALL_ACTION: &str = "taiki-e/install-action@ddbdb3c12fbe943b2930a6348dda5ca57d70454f";
const DRIFTED_INSTALL_ACTION: &str =
    "taiki-e/install-action@0123456789abcdef0123456789abcdef01234567";
const B3SUM_URL: &str =
    "https://github.com/BLAKE3-team/BLAKE3/releases/download/1.8.5/b3sum_linux_x64_bin";
const B3SUM_DIGEST: &str = "f50bce4fc682c2eba7e417fdc271c3e7ea6e9511568213878dbf2c115facf6f4";
const POLICY_TOOLS: &str = "          tool: cargo-deny@0.18.9,cargo-audit@0.22.0\n";
const RUNNER: &str = "    runs-on: ubuntu-latest\n";
const STRACE_STEP_NAME: &str = "      - name: Install Linux syscall observation tool\n";
const POLICY_INSTALL_STEP: &str = concat!(
    "      - name: Install dependency policy tools\n",
    "        uses: taiki-e/install-action@ddbdb3c12fbe943b2930a6348dda5ca57d70454f # v2.90.18\n",
    "        with:\n",
    "          tool: cargo-deny@0.18.9,cargo-audit@0.22.0\n",
);
const QUALITY_INSTALL_STEP: &str = concat!(
    "      - name: Install independent vector tool\n",
    "        run: |\n",
    "          curl --proto '=https' --tlsv1.2 --fail --silent --show-error --location --output \"$RUNNER_TEMP/b3sum\" \"https://github.com/BLAKE3-team/BLAKE3/releases/download/1.8.5/b3sum_linux_x64_bin\"\n",
    "          echo \"f50bce4fc682c2eba7e417fdc271c3e7ea6e9511568213878dbf2c115facf6f4  $RUNNER_TEMP/b3sum\" | sha256sum --check --strict\n",
    "          sudo install --mode 0755 \"$RUNNER_TEMP/b3sum\" /usr/local/bin/b3sum\n",
    "          b3sum --version\n",
);

// Oracle: the fixture restates the reviewed install steps of the committed CI
// workflow; `committed_workflow_satisfies_the_tool_install_contract` binds the
// contract to the committed file itself.
const WORKFLOW: &str = r#"name: CI
jobs:
  quality:
    name: Rust quality gates
    runs-on: ubuntu-latest
    steps:
      - name: Check out repository
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - name: Install pinned toolchain
        run: rustup show
      - name: Install Linux syscall observation tool
        run: |
          sudo apt-get update
          sudo apt-get install --yes strace
          strace --version
      - name: Install independent vector tool
        run: |
          curl --proto '=https' --tlsv1.2 --fail --silent --show-error --location --output "$RUNNER_TEMP/b3sum" "https://github.com/BLAKE3-team/BLAKE3/releases/download/1.8.5/b3sum_linux_x64_bin"
          echo "f50bce4fc682c2eba7e417fdc271c3e7ea6e9511568213878dbf2c115facf6f4  $RUNNER_TEMP/b3sum" | sha256sum --check --strict
          sudo install --mode 0755 "$RUNNER_TEMP/b3sum" /usr/local/bin/b3sum
          b3sum --version
      - name: Test debug profile
        run: cargo test --workspace --all-features --locked
  dependency-policy:
    name: Dependency policy
    runs-on: ubuntu-latest
    steps:
      - name: Check out repository
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - name: Install pinned toolchain
        run: rustup show
      - name: Install dependency policy tools
        uses: taiki-e/install-action@ddbdb3c12fbe943b2930a6348dda5ca57d70454f # v2.90.18
        with:
          tool: cargo-deny@0.18.9,cargo-audit@0.22.0
      - name: Check dependency policy
        run: cargo deny --workspace check
  debug-tests:
    name: Rust debug tests
    runs-on: ubuntu-latest
    steps:
      - name: Check out repository
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - name: Restore Rust build cache
        uses: actions/cache@55cc8345863c7cc4c66a329aec7e433d2d1c52a9 # v6.1.0
        with:
          path: |
            ~/.cargo/registry/index/
            ~/.cargo/registry/cache/
            ~/.cargo/git/db/
            target/
            !target/*/incremental/
          key: tests-debug-${{ runner.os }}-${{ runner.arch }}-${{ hashFiles('Cargo.lock', 'rust-toolchain.toml') }}
      - name: Install independent vector tool
        run: |
          curl --proto '=https' --tlsv1.2 --fail --silent --show-error --location --output "$RUNNER_TEMP/b3sum" "https://github.com/BLAKE3-team/BLAKE3/releases/download/1.8.5/b3sum_linux_x64_bin"
          echo "f50bce4fc682c2eba7e417fdc271c3e7ea6e9511568213878dbf2c115facf6f4  $RUNNER_TEMP/b3sum" | sha256sum --check --strict
          sudo install --mode 0755 "$RUNNER_TEMP/b3sum" /usr/local/bin/b3sum
          b3sum --version
  release-tests:
    name: Rust release tests
    runs-on: ubuntu-latest
    steps:
      - name: Install independent vector tool
        run: |
          curl --proto '=https' --tlsv1.2 --fail --silent --show-error --location --output "$RUNNER_TEMP/b3sum" "https://github.com/BLAKE3-team/BLAKE3/releases/download/1.8.5/b3sum_linux_x64_bin"
          echo "f50bce4fc682c2eba7e417fdc271c3e7ea6e9511568213878dbf2c115facf6f4  $RUNNER_TEMP/b3sum" | sha256sum --check --strict
          sudo install --mode 0755 "$RUNNER_TEMP/b3sum" /usr/local/bin/b3sum
          b3sum --version
  filesystem-campaigns:
    name: Provisioned filesystem campaigns
    runs-on: ubuntu-latest
    steps:
      - name: Install Btrfs tools
        run: |
          sudo apt-get update
          sudo apt-get install --yes btrfs-progs
          mkfs.btrfs --version
"#;

/// Splits the fixture into its quality and dependency-policy sections.
fn job_sections() -> (&'static str, &'static str) {
    let boundary = WORKFLOW
        .find("  dependency-policy:\n")
        .unwrap_or(WORKFLOW.len());
    WORKFLOW.split_at(boundary)
}

/// Replaces the first `from` inside the quality job only.
fn mutate_quality(from: &str, to: &str) -> String {
    let (quality, policy) = job_sections();
    assert!(quality.contains(from), "quality fixture lacks {from:?}");
    format!("{}{policy}", quality.replacen(from, to, 1))
}

/// Replaces the first `from` inside the dependency-policy job only.
fn mutate_policy(from: &str, to: &str) -> String {
    let (quality, policy) = job_sections();
    assert!(policy.contains(from), "policy fixture lacks {from:?}");
    format!("{quality}{}", policy.replacen(from, to, 1))
}

#[test]
fn reviewed_tool_install_steps_are_admitted() {
    let result = admit(WORKFLOW);

    assert!(result.is_ok(), "observed {result:?}");
}

#[test]
fn committed_workflow_satisfies_the_tool_install_contract() {
    let result = admit(COMMITTED_WORKFLOW);

    assert!(result.is_ok(), "observed {result:?}");
}

fn assert_job_refusal(result: &Result<(), DocumentationError>, job: &str, expected: &str) {
    assert!(
        matches!(
            result,
            Err(DocumentationError::RepositoryContractAt {
                path: CI_PATH,
                subject,
                requirement,
            }) if subject == job && *requirement == expected
        ),
        "expected `{expected}` at `{job}`; observed {result:?}"
    );
}

/// Asserts a refusal that names one field with its expected and observed values.
fn assert_value_refusal(
    result: &Result<(), DocumentationError>,
    field: &str,
    expected: &str,
    observed: &str,
) {
    assert!(
        matches!(
            result,
            Err(DocumentationError::RepositoryValue {
                path: CI_PATH,
                field: refused,
                expected: required,
                observed: Some(found),
            }) if *refused == field && *required == expected && found == observed
        ),
        "expected `{field}` to require {expected:?}, observing {observed:?}; observed {result:?}"
    );
}
