//! This module owns the install-step shape, multiplicity and run-command laws.

use super::super::super::tool_install::admit;
use super::{QUALITY_INSTALL_STEP, assert_job_refusal, mutate_policy, mutate_quality};

#[test]
fn guarded_tool_install_step_is_refused() {
    let workflow = mutate_quality(
        "        uses: taiki-e/install-action@",
        "        if: false\n        uses: taiki-e/install-action@",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.quality",
        "tool install step fields are reviewed",
    );
}

#[test]
fn tool_install_step_environment_is_refused() {
    let workflow = mutate_policy(
        "        uses: taiki-e/install-action@",
        "        env:\n          CARGO_HOME: /tmp/elsewhere\n        uses: taiki-e/install-action@",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.dependency-policy",
        "tool install step fields are reviewed",
    );
}

#[test]
fn missing_tool_install_step_is_refused() {
    let workflow = mutate_quality(QUALITY_INSTALL_STEP, "");

    assert_job_refusal(
        &admit(&workflow),
        "jobs.quality",
        "tool install action runs exactly once",
    );
}

#[test]
fn repeated_tool_install_step_is_refused() {
    let workflow = mutate_quality(QUALITY_INSTALL_STEP, &QUALITY_INSTALL_STEP.repeat(2));

    assert_job_refusal(
        &admit(&workflow),
        "jobs.quality",
        "tool install action runs exactly once",
    );
}

#[test]
fn unreviewed_action_in_a_tool_install_job_is_refused() {
    let workflow = mutate_policy(
        "      - name: Check dependency policy\n",
        concat!(
            "      - name: Restore cache\n",
            "        uses: actions/cache@0123456789abcdef0123456789abcdef01234567\n",
            "      - name: Check dependency policy\n",
        ),
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.dependency-policy",
        "job actions are reviewed",
    );
}

#[test]
fn changed_package_install_command_is_refused() {
    let workflow = mutate_quality(
        "sudo apt-get install --yes strace\n",
        "sudo apt-get install --yes strace ltrace\n",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.quality",
        "run commands that install tools are reviewed",
    );
}

#[test]
fn unreviewed_cargo_install_command_is_refused() {
    let workflow = mutate_policy(
        "        run: cargo deny check\n",
        "        run: cargo install cargo-deny && cargo deny check\n",
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.dependency-policy",
        "run commands that install tools are reviewed",
    );
}
