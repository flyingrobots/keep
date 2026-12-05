//! This module owns the laws that pin the `b3sum` release download in the
//! `quality` job: the digest, the source URL and the step's presence.

use super::super::super::tool_install::admit;
use super::{
    B3SUM_DIGEST, B3SUM_URL, DRIFTED_INSTALL_ACTION, INSTALL_ACTION, QUALITY_INSTALL_STEP,
    assert_job_refusal, mutate_quality,
};

const REFUSAL: &str = "run commands that install tools are reviewed";

#[test]
fn quality_job_refuses_a_changed_b3sum_digest() {
    let changed = B3SUM_DIGEST.replacen('f', "e", 1);
    let workflow = mutate_quality(B3SUM_DIGEST, &changed);

    assert_job_refusal(&admit(&workflow), "jobs.quality", REFUSAL);
}

#[test]
fn quality_job_refuses_a_changed_b3sum_url() {
    let workflow = mutate_quality(B3SUM_URL, &B3SUM_URL.replace("1.8.5", "1.8.6"));

    assert_job_refusal(&admit(&workflow), "jobs.quality", REFUSAL);
}

#[test]
fn quality_job_refuses_a_b3sum_download_that_skips_the_digest_check() {
    let workflow = mutate_quality(" | sha256sum --check --strict", " > /dev/null");

    assert_job_refusal(&admit(&workflow), "jobs.quality", REFUSAL);
}

#[test]
fn quality_job_refuses_the_unpinned_install_action_for_b3sum() {
    let action =
        format!("        uses: {INSTALL_ACTION}\n        with:\n          tool: b3sum@1.8.5\n");
    let workflow = mutate_quality(
        QUALITY_INSTALL_STEP,
        &format!("      - name: Install independent vector tool\n{action}"),
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.quality",
        "job actions are reviewed",
    );
}

#[test]
fn quality_job_refuses_a_drifted_install_action_pin() {
    let workflow = mutate_quality(
        QUALITY_INSTALL_STEP,
        &format!("{QUALITY_INSTALL_STEP}      - uses: {DRIFTED_INSTALL_ACTION}\n"),
    );

    assert_job_refusal(
        &admit(&workflow),
        "jobs.quality",
        "job actions are reviewed",
    );
}
