//! This module owns the declared documentation-policy test set.
//!
//! Every test under `documentation_integrity` in the `xtask` unit-test
//! executable is named here with the narrowest size class that honestly
//! describes what the test does. The runner refuses to start when this list
//! and the executable disagree, so a new test cannot run unprofiled by
//! omission and a renamed test cannot pass by selecting nothing.

use super::declared_set::{DeclaredSet, DeclaredTest};
use super::error::ResourceProfileError;
use super::profile_limits::ResourceClass;
use super::test_executable::TestTarget;

/// The unit-test executable of the `xtask` binary target.
pub(super) const TARGET: TestTarget = TestTarget {
    package: "xtask",
    selector: "--bin",
    name: "xtask",
};

/// This file, as a drift refusal names it.
const DECLARATION: &str = "xtask/src/resource_profile/declared_documentation_tests.rs";

/// The libtest name prefix that scopes the declared set.
pub(super) const SCOPE: &str = "documentation_integrity::";

/// Returns the declared set with each name qualified by [`SCOPE`].
pub(super) fn declared() -> Result<DeclaredSet, ResourceProfileError> {
    let small = SMALL.iter().map(|name| (name, ResourceClass::Small));
    let medium = MEDIUM.iter().map(|name| (name, ResourceClass::Medium));
    DeclaredSet::new(
        DECLARATION,
        small
            .chain(medium)
            .map(|(name, class)| DeclaredTest::new(format!("{SCOPE}{name}"), class))
            .collect(),
    )
}

/// Tests that compute in memory on values built inside the test.
const SMALL: &[&str] = &[
    "contributor_contract::tests::contributor_commands_cover_staged_and_unstaged_whitespace",
    "contributor_contract::tests::separate_change_checks_are_admitted",
    "contributor_contract::tests::whole_tree_whitespace_replacement_is_refused",
    "corpus::tests::aggregate_documentation_bytes_are_bounded_with_checked_accounting",
    "dependabot::tests::a_standalone_manifest_still_needs_its_own_update_scope",
    "dependabot::tests::a_workspace_member_listed_as_an_update_scope_is_refused",
    "dependabot::tests::complete_uniform_dependabot_policy_is_admitted",
    "dependabot::tests::duplicate_update_scope_is_refused",
    "dependabot::tests::duplicate_yaml_mapping_keys_are_refused_before_policy_admission",
    "dependabot::tests::missing_manifest_scope_is_refused",
    "dependabot::tests::nonuniform_maintenance_policy_is_refused",
    "dependabot::tests::prefix_confusable_maintenance_values_are_refused",
    "dependabot::tests::unprovable_workspace_member_lists_are_refused",
    "dependabot::tests::update_block_with_both_directory_forms_is_refused",
    "dependabot::tests::workspace_members_exclude_the_root_and_name_exact_directories",
    "dependabot::tests::workspace_members_need_no_update_scope_of_their_own",
    "execution::finish_tests::tool_and_snapshot_cleanup_failures_are_both_reported",
    "execution::refusal_check::tests::exact_tool_failure_is_executable_refusal_evidence",
    "execution::refusal_check::tests::successful_malformed_input_is_a_typed_evidence_failure",
    "execution::tests::admitted_tools_run_with_exact_arguments_and_silent_success",
    "execution::tests::documentation_tools_receive_only_reviewed_environment",
    "execution::tests::link_check_runs_after_markdownlint_returns_nonzero",
    "execution::tests::simultaneous_markdown_failures_are_both_reported",
    "execution::tests::unreviewed_version_stops_before_tool_execution",
    "execution::witness_schema::tests::a_missing_fixture_is_an_infrastructure_failure",
    "execution::witness_schema::tests::a_rejected_fixture_reported_valid_is_refused_by_name",
    "execution::witness_schema::tests::a_report_line_outside_the_narrow_form_is_refused_with_the_line",
    "execution::witness_schema::tests::a_report_that_omits_or_reorders_a_fixture_is_refused",
    "execution::witness_schema::tests::a_schema_that_fails_to_compile_is_not_a_rejection",
    "execution::witness_schema::tests::an_accepted_fixture_reported_invalid_is_refused_by_name",
    "execution::witness_schema::tests::an_exit_code_that_disagrees_with_the_report_is_refused",
    "execution::witness_schema::tests::an_unlisted_exit_code_or_a_signal_is_an_infrastructure_failure",
    "execution::witness_schema::tests::an_unreviewed_adapter_version_stops_before_validation",
    "execution::witness_schema::tests::every_fixture_judged_as_listed_is_admitted_in_one_validation_run",
    "execution::witness_schema::tests::every_listed_fixture_path_is_reported_without_json_escaping",
    "node_toolchain::tests::admitted_node_toolchain_is_exact_and_lockfile_installed",
    "node_toolchain::tests::ajv_version_drift_is_refused",
    "node_toolchain::tests::a_second_ajv_anywhere_in_the_lock_is_refused",
    "node_toolchain::tests::comments_cannot_mask_an_unlocked_installer",
    "node_toolchain::tests::dead_shell_structure_cannot_mask_an_unreviewed_command",
    "node_toolchain::tests::dependency_overrides_are_refused",
    "node_toolchain::tests::dependency_version_drift_is_refused",
    "node_toolchain::tests::duplicate_object_members_are_refused_at_every_depth",
    "node_toolchain::tests::manifest_dependency_version_drift_is_refused",
    "node_toolchain::tests::missing_dependency_coordinate_is_refused_precisely",
    "node_toolchain::tests::missing_package_provenance_is_refused",
    "node_toolchain::tests::unlocked_installer_is_refused",
    "tool::tests::every_reviewed_tool_version_is_admitted_exactly",
    "tool::tests::every_unreviewed_tool_version_is_refused",
    "tool::tests::tool_arguments_preserve_the_reviewed_execution_boundary",
    "workflow_contract::tests::action_steps::actions_and_commands_execute_in_one_reviewed_order",
    "workflow_contract::tests::action_steps::checkout_of_an_unreviewed_revision_does_not_satisfy_the_contract",
    "workflow_contract::tests::action_steps::documentation_actions_execute_in_reviewed_order",
    "workflow_contract::tests::action_steps::drifted_checkout_action_does_not_satisfy_the_contract",
    "workflow_contract::tests::action_steps::unreviewed_action_steps_do_not_satisfy_the_contract",
    "workflow_contract::tests::documentation_job_delegates_once_to_the_rust_boundary",
    "workflow_contract::tests::documentation_job_refuses_python_execution",
    "workflow_contract::tests::documentation_job_refuses_unclassified_step_mappings",
    "workflow_contract::tests::documentation_job_requires_reviewed_workflow_triggers",
    "workflow_contract::tests::documentation_job_requires_the_malformed_input_regressions",
    "workflow_contract::tests::execution_context::action_environment_cannot_change_reviewed_execution",
    "workflow_contract::tests::execution_context::custom_run_shell_cannot_impersonate_a_required_command",
    "workflow_contract::tests::execution_context::documentation_job_cannot_extend_its_reviewed_deadline",
    "workflow_contract::tests::execution_context::documentation_job_cannot_move_to_an_unreviewed_runner",
    "workflow_contract::tests::execution_context::job_run_defaults_cannot_replace_required_commands",
    "workflow_contract::tests::execution_context::workflow_cannot_grant_write_all_permissions",
    "workflow_contract::tests::execution_context::workflow_content_permission_cannot_grant_write_authority",
    "workflow_contract::tests::execution_context::workflow_run_defaults_cannot_replace_required_commands",
    "workflow_contract::tests::failure_tolerant_documentation_jobs_do_not_satisfy_the_contract",
    "workflow_contract::tests::failure_tolerant_required_commands_do_not_satisfy_the_contract",
    "workflow_contract::tests::guarded_documentation_jobs_do_not_satisfy_the_contract",
    "workflow_contract::tests::guarded_required_commands_do_not_satisfy_the_contract",
    "workflow_contract::tests::inert_yaml_cannot_impersonate_documentation_commands",
    "workflow_contract::tests::node_setup::additional_unpinned_node_setup_does_not_satisfy_the_contract",
    "workflow_contract::tests::node_setup::documentation_job_requires_the_pinned_node_action_once",
    "workflow_contract::tests::node_setup::documentation_job_requires_the_reviewed_node_version",
    "workflow_contract::tests::node_setup::drifted_node_setup_does_not_satisfy_the_contract",
    "workflow_contract::tests::node_setup::duplicate_pinned_node_setup_is_refused_for_multiplicity",
    "workflow_contract::tests::node_setup::failure_tolerant_node_setup_does_not_satisfy_the_contract",
    "workflow_contract::tests::node_setup::guarded_node_setup_does_not_satisfy_the_contract",
    "workflow_contract::tests::non_string_run_values_are_refused",
    "workflow_contract::tests::tool_install_mutations::action_pins_and_tool_inputs::dependency_policy_job_refuses_a_changed_install_action_pin",
    "workflow_contract::tests::tool_install_mutations::action_pins_and_tool_inputs::dependency_policy_job_refuses_a_changed_install_fallback",
    "workflow_contract::tests::tool_install_mutations::action_pins_and_tool_inputs::dependency_policy_job_refuses_an_unversioned_tool_input",
    "workflow_contract::tests::tool_install_mutations::action_pins_and_tool_inputs::quality_job_refuses_a_changed_checkout_pin",
    "workflow_contract::tests::tool_install_mutations::b3sum_release_install::quality_job_refuses_a_b3sum_download_that_skips_the_digest_check",
    "workflow_contract::tests::tool_install_mutations::b3sum_release_install::quality_job_refuses_a_changed_b3sum_digest",
    "workflow_contract::tests::tool_install_mutations::b3sum_release_install::quality_job_refuses_a_changed_b3sum_url",
    "workflow_contract::tests::tool_install_mutations::b3sum_release_install::quality_job_refuses_any_install_action",
    "workflow_contract::tests::tool_install_mutations::b3sum_release_install::quality_job_refuses_the_unpinned_install_action_for_b3sum",
    "workflow_contract::tests::tool_install_mutations::committed_workflow_satisfies_the_tool_install_contract",
    "workflow_contract::tests::tool_install_mutations::install_steps::changed_package_install_command_is_refused",
    "workflow_contract::tests::tool_install_mutations::install_steps::dependency_policy_job_refuses_a_missing_tool_install_step",
    "workflow_contract::tests::tool_install_mutations::install_steps::dependency_policy_job_refuses_a_repeated_tool_install_step",
    "workflow_contract::tests::tool_install_mutations::install_steps::guarded_tool_install_step_is_refused",
    "workflow_contract::tests::tool_install_mutations::install_steps::missing_tool_install_step_is_refused",
    "workflow_contract::tests::tool_install_mutations::install_steps::repeated_tool_install_step_is_refused",
    "workflow_contract::tests::tool_install_mutations::install_steps::reviewed_install_command_refuses_a_custom_shell",
    "workflow_contract::tests::tool_install_mutations::install_steps::reviewed_install_command_refuses_a_guard",
    "workflow_contract::tests::tool_install_mutations::install_steps::reviewed_install_command_refuses_step_environment",
    "workflow_contract::tests::tool_install_mutations::install_steps::tool_install_step_environment_is_refused",
    "workflow_contract::tests::tool_install_mutations::install_steps::unreviewed_action_in_a_tool_install_job_is_refused",
    "workflow_contract::tests::tool_install_mutations::install_steps::unreviewed_cargo_install_command_is_refused",
    "workflow_contract::tests::tool_install_mutations::job_shape::absent_tool_install_job_is_refused",
    "workflow_contract::tests::tool_install_mutations::job_shape::dependency_policy_job_refuses_a_job_condition",
    "workflow_contract::tests::tool_install_mutations::job_shape::dependency_policy_job_refuses_an_unreviewed_runner",
    "workflow_contract::tests::tool_install_mutations::job_shape::dependency_policy_job_refuses_failure_tolerance",
    "workflow_contract::tests::tool_install_mutations::job_shape::dependency_policy_job_refuses_its_own_permission_grant",
    "workflow_contract::tests::tool_install_mutations::job_shape::job_container_override_is_refused",
    "workflow_contract::tests::tool_install_mutations::job_shape::job_environment_override_is_refused",
    "workflow_contract::tests::tool_install_mutations::job_shape::quality_job_refuses_a_condition_written_as_an_expression",
    "workflow_contract::tests::tool_install_mutations::job_shape::quality_job_refuses_a_job_condition",
    "workflow_contract::tests::tool_install_mutations::job_shape::quality_job_refuses_a_permission_mapping",
    "workflow_contract::tests::tool_install_mutations::job_shape::quality_job_refuses_an_unreviewed_runner",
    "workflow_contract::tests::tool_install_mutations::job_shape::quality_job_refuses_failure_tolerance",
    "workflow_contract::tests::tool_install_mutations::job_shape::quality_job_refuses_its_own_permission_grant",
    "workflow_contract::tests::tool_install_mutations::job_shape::refused_job_key_with_an_integer_is_reported_as_that_integer",
    "workflow_contract::tests::tool_install_mutations::job_shape::refused_job_key_with_no_value_is_reported_as_empty",
    "workflow_contract::tests::tool_install_mutations::reviewed_job_keys::dependency_policy_job_refuses_a_dependency_on_another_job",
    "workflow_contract::tests::tool_install_mutations::reviewed_job_keys::dependency_policy_job_refuses_a_strategy",
    "workflow_contract::tests::tool_install_mutations::reviewed_job_keys::dependency_policy_job_refuses_an_unreviewed_job_key",
    "workflow_contract::tests::tool_install_mutations::reviewed_job_keys::quality_job_refuses_a_deployment_environment",
    "workflow_contract::tests::tool_install_mutations::reviewed_job_keys::quality_job_refuses_an_unreviewed_job_key",
    "workflow_contract::tests::tool_install_mutations::reviewed_job_keys::quality_job_refuses_its_own_concurrency_group",
    "workflow_contract::tests::tool_install_mutations::reviewed_tool_install_steps_are_admitted",
    "workflow_contract::tests::unreviewed_python_executables_are_refused",
];

/// Tests that write owned scratch files or run local child processes.
const MEDIUM: &[&str] = &[
    "corpus::replacement_tests::added_source_refuses_the_admitted_corpus",
    "corpus::replacement_tests::selected_source_replacement_refuses_the_admitted_corpus",
    "corpus::replacement_tests::source_replaced_between_identity_and_membership_checks_is_refused",
    "corpus::tests::fifo_workflow_is_refused",
    "corpus::tests::markdown_corpus_is_the_sorted_present_repository_set",
    "corpus::tests::non_utf8_markdown_path_is_refused",
    "corpus::tests::oversized_markdown_is_refused_before_external_validation",
    "corpus::tests::repository_configured_global_ignores_cannot_change_the_corpus",
    "corpus::tests::symlinked_markdown_is_refused",
    "corpus::tests::transient_repository_replacement_cannot_redirect_the_corpus",
    "corpus::tests::workflow_corpus_is_the_sorted_present_repository_set",
    "dependabot::tests::committed_dependabot_policy_covers_every_tracked_manifest",
    "execution::snapshot::tests::non_markdown_link_target_preserves_admitted_bytes",
    "execution::snapshot::tests::nonregular_link_target_is_refused_before_validation",
    "execution::tests::corpus_guard_executes_against_the_admitted_source_snapshot",
    "execution::witness_schema::tests::the_listed_fixtures_are_exactly_the_committed_ones",
    "node_toolchain::tests::committed_node_toolchain_satisfies_the_rust_law",
    "node_toolchain::tests::lock_graph::unreviewed_lock_graph_changes_are_refused",
    "repository_text::tests::repository_policy_identity_is_revalidated_after_admission",
    "repository_text::tests::repository_policy_reads_are_utf8_and_bounded",
    "repository_text::tests::repository_policy_reads_refuse_bytes_beyond_the_bound",
    "tests::fixed_policy_replacement_during_tool_execution_is_refused",
    "workflow_contract::tests::committed_documentation_job_uses_the_rust_boundary",
];
