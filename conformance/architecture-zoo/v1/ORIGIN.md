# Architecture Zoo Origin

## Provenance

- Created: 2026-12-05, for issue
  [#284](https://github.com/flyingrobots/keep/issues/284).
- Governing decision: the ruling of 2026-12-05 on issue
  [#251](https://github.com/flyingrobots/keep/issues/251). A replacement for
  the import-direction resolver must be tested against adversarial fixtures,
  and the resolver's behaviour is to be captured before it is removed.
- Law: [ADR-0004](../../../docs/adr/0004-hexagonal-boundary-architecture.md).
- Mechanism recorded: the resolver in
  `xtask/src/source_structure/import_direction/`, through
  `observed_adapter_imports`, which is the law without its exception list.
- Blind-spot sources: `xtask/src/source_structure/rationale.md` and the
  record for [#255](https://github.com/flyingrobots/keep/issues/255).

## Construction

Each fixture's files and its `truth`, `reached_from`, `adapter_item` and
`statement` were written by hand. The manifest was first committed with
`not-yet-run` in every `resolver` field and an empty `resolver.tsv`; the laws
that hold the record to the live resolver failed. The resolver was then run
over every assembled tree, and the `resolver` column and `resolver.tsv` were
filled from what it did. The resolver was not changed.

Seventeen violations pass in silence and are listed in the
[README](README.md#what-the-resolver-cannot-enforce). Thirteen show blind
spots the rationale or the record for #255 already described; four were not
known before the corpus was written.

## Fixtures carried from the resolver's tests

The resolver's tests build their fixtures as string literals in
`xtask/src/source_structure/import_direction/tests.rs` and
`tests/{evasions,resolution_bounds,module_placement,refusals}.rs`. Each test
that expresses a violation, an evasion, a lawful control or a refused source
has a fixture here. The tests stay where they are.

Three changes were made in carrying them, none of which changes what the
resolver does:

- The governed file is `src/store.rs` where the test used `src/reference.rs`,
  because `reference` is about to stop being governed (issue
  [#281](https://github.com/flyingrobots/keep/issues/281)).
- `todo()` is written `todo!()`, and the base tree gives `adapters` real
  files, so that a fixture is a program `rustc` accepts wherever its
  construct allows.
- Changes specific to one fixture are stated in its row below.

| Test | Fixture |
| --- | --- |
| `a_governed_module_that_names_only_core_items_is_clean` | `lawful-core-names-only` |
| `a_direct_adapter_path_is_named_by_its_final_segment` | `direct-adapter-path` |
| `an_adapter_item_imported_through_the_crate_root_reexport_is_named` | `reexport-crate-root` |
| `a_renamed_adapter_import_is_named_by_the_adapter_name` | `renamed-root-reexport` |
| `every_adapter_leaf_of_a_nested_use_group_is_named` | `direct-nested-use-group` |
| `an_adapter_name_used_through_a_root_glob_is_named` | `glob-root-used` |
| `a_root_glob_whose_adapter_names_go_unused_is_clean` | `lawful-glob-root-unused` |
| `a_glob_over_an_adapter_module_is_named_as_unbounded` | `glob-adapter-module` |
| `an_adapter_name_reached_through_super_is_named_in_the_child` | `nested-child-names-parent-import` |
| `an_adapter_name_inherited_by_a_super_glob_is_named_in_the_child` | `nested-child-inherits-by-super-glob` |
| `an_aliased_adapter_module_does_not_hide_the_items_named_through_it` | `renamed-adapter-module` |
| `a_qualified_adapter_path_outside_any_use_item_is_named` | `qualified-path-in-expression` |
| `an_adapter_item_reexported_by_an_ungoverned_module_is_named` | `reexport-ungoverned-module` |
| `an_adapter_item_named_through_the_crate_self_alias_is_named` | `direct-crate-self-alias` for the import and `qualified-crate-self-alias` for the path, so that each has one cause |
| `comments_and_string_literals_that_spell_an_import_are_not_imports` | `lawful-comments-and-strings`, in `pipeline` |
| `a_test_module_is_governed_like_any_other` | `cfg-test-module` |
| `a_path_attribute_places_the_module_it_annotates` | `path-attribute-places-module` |
| `an_ungoverned_module_may_name_adapter_items` | `lawful-ungoverned-module-names-adapter` |
| `super_written_after_self_still_climbs_to_the_parent` | `nested-self-super` |
| `a_crate_self_alias_declared_in_a_governed_module_is_followed` | `direct-local-crate-alias` |
| `a_core_qualified_include_in_a_governed_module_is_refused` | `include-core-qualified`, with the spliced file added |
| `a_std_qualified_include_in_a_governed_module_is_refused` | `include-std-qualified`, with the spliced file added |
| `a_type_alias_in_an_ungoverned_module_does_not_launder_an_adapter_item` | `alias-in-ungoverned-module` |
| `a_type_alias_at_the_crate_root_does_not_launder_an_adapter_item` | `alias-at-crate-root` |
| `an_associated_type_is_not_a_name_of_its_module` | `lawful-associated-type-is-not-a-module-item` |
| `a_raw_identifier_spelling_a_keyword_is_not_that_keyword` | `lawful-raw-identifier-keywords` |
| `inline_modules_twinned_by_cfg_are_read_as_one_module` | `cfg-twinned-inline-modules` |
| `a_raw_spelled_reexport_is_the_name_it_denotes` | `direct-raw-identifier-item` |
| `a_raw_spelled_adapter_module_is_the_adapter_module` | `direct-raw-identifier-adapter-module` |
| `a_raw_spelled_name_in_type_position_is_the_name_it_denotes` | `qualified-raw-identifier` |
| `a_raw_spelled_include_in_a_governed_module_is_refused` | `include-raw-identifier`, with the spliced file added |
| `a_renamed_include_import_in_a_governed_module_is_refused` | `include-renamed-import`, with the spliced file added |
| `a_reexport_chain_of_sixteen_lookups_is_followed_to_the_adapter` | `reexport-chain-sixteen-lookups` |
| `a_reexport_chain_of_seventeen_lookups_is_refused` | `reexport-chain-seventeen-lookups` |
| `a_named_binding_shadows_a_glob_in_the_module_a_glob_reads` | `lawful-glob-shadowed-by-named-binding` |
| `a_glob_supplied_adapter_name_with_no_named_shadow_is_still_named` | `glob-ungoverned-facade` |
| `an_adapter_name_from_a_later_glob_is_not_hidden_by_an_earlier_clean_one` | `cfg-twinned-globs` |
| `a_module_that_loads_its_own_declaring_file_is_refused_and_terminates` | `lawful-path-dormant-self-load` |
| `a_module_that_loads_an_ancestor_file_through_a_child_is_refused` | `lawful-path-dormant-ancestor-load` |
| `one_file_may_be_loaded_by_two_separate_branches` | `path-one-file-two-branches`; the shared file is `both.rs`, because `shared.rs` is a forbidden filename |
| `an_escape_in_a_path_attribute_is_decoded_before_the_file_is_sought` | `path-escape-decoded` |
| `a_raw_string_path_attribute_is_taken_verbatim` | `path-raw-string-verbatim` |
| `a_path_attribute_inside_an_inline_module_starts_at_that_modules_directory` | `path-inside-inline-module` |
| `a_path_attribute_inside_an_inline_module_of_a_directory_owner_omits_the_file_stem` | `path-inside-inline-module-of-directory-owner` |
| `an_absolute_path_attribute_is_refused_and_not_rebased` | `path-absolute` |
| `an_inline_adapter_module_is_not_descended_into` | `inline-adapter-module` |
| `a_crate_that_no_longer_declares_a_governed_module_is_refused` | `lawful-governed-module-undeclared`, which drops `store` where the test drops `reference` |
| `a_crate_that_no_longer_declares_the_adapter_module_is_refused` | `adapter-module-undeclared` |
| `a_declared_module_without_a_file_is_refused_with_its_candidates` | `module-without-file` |
| `a_module_with_two_candidate_files_is_refused` | `module-with-two-files` |
| `an_unterminated_string_is_refused_at_its_opening_offset` | `unterminated-string` |
| `a_use_item_that_is_not_a_use_tree_is_refused` | `lawful-macro-use-with-metavariable-uninvoked`; `macro-use-with-metavariable` adds an invocation that makes it a violation |
| `a_governed_module_that_includes_unread_source_is_refused` | `include-in-governed-module`, with the spliced file added |
| `an_unclosed_inline_module_is_refused` | `unclosed-inline-module` |
| `a_closing_brace_that_closes_nothing_is_refused` | `stray-closing-brace` |
| `a_path_attribute_on_an_inline_module_is_refused` | `lawful-path-attribute-on-inline-module` |
| `inline_modules_nested_past_the_depth_limit_are_refused` | `lawful-inline-modules-seventeen-deep` |
| `one_module_placed_in_two_files_is_refused` | `cfg-twinned-module-files`, with opposite `cfg`s on the two declarations and an adapter import in the first file, which makes it valid Rust and a violation |
| `a_use_item_that_expands_to_the_segment_bound_is_admitted` | `lawful-use-item-at-segment-bound` |
| `a_use_item_that_expands_past_the_segment_bound_is_refused` | `lawful-use-item-past-segment-bound` |

Not carried, because a fixture cannot express them:

- `a_crate_without_its_root_file_is_refused`: a fixture lays files over the
  base tree and cannot remove the crate root.
- `a_source_one_byte_past_the_bound_is_refused`,
  `a_source_exactly_at_the_bound_is_admitted` and
  `a_source_that_is_not_utf8_is_refused`: they test the admission of source
  bytes before resolution, on a 1 MiB input and on a byte that is not text.
- `the_include_refusal_message_is_true_of_the_macro_and_of_an_import`: it
  tests the wording of a message.
- The laws in `tests/work_budget.rs` and `tests/exception_list.rs`: the first
  generate meshes of modules to exhaust a work budget, and the second test
  the exception list, which the corpus does not use.

## Fixtures written for the corpus

Forty-two fixtures have no test behind them. They cover the two required
categories the tests did not (`macro-generated`, `new-module`), the
associated-type collision modelled on `ContentReads::ReconstructionError`,
the documented blind spots, a violation in `authenticated_read`, and
constructs near an existing test:

`renamed-twice`, `reexport-named-like-child-module`,
`reexport-named-like-top-level-module`, `glob-adapter-enum-variants`,
`glob-super`, `lawful-glob-shadowed-by-local-item`,
`nested-super-path-to-root`, `nested-inline-module`,
`nested-child-super-super`, `qualified-full-adapter-path`,
`qualified-generic-argument`, `qualified-turbofish-argument`,
`macro-type-from-ungoverned-module`, `macro-import-from-ungoverned-module`,
`macro-defined-in-governed-module`, `macro-assembles-path-from-fragments`,
`cfg-attr-path-with-decoy`, `cfg-attr-path-without-decoy`,
`lawful-cfg-disabled-import`, `lawful-associated-type-projection`,
`lawful-associated-type-projection-beside-glob`,
`associated-type-bound-to-adapter-item`,
`associated-type-projection-on-core-type`, `new-top-level-module`,
`new-inline-top-level-module`, `new-child-of-governed-module`,
`alias-generic`, `alias-wrapping`, `alias-block-local-returned`,
`include-in-ungoverned-module`, `include-reexported-by-ungoverned-module`,
`inherent-method-implemented-by-adapter`,
`direct-import-in-authenticated-read`, `value-const-of-adapter-type`,
`value-static-of-adapter-type`, `value-function-returns-adapter-type`,
`lawful-item-beside-adapter-glob`, `lawful-glob-shadowed-by-field-name`,
`lawful-mod-item-in-macro-body`, `lawful-import-of-item-named-include`,
`glob-chain-at-depth-limit`, `glob-chain-past-depth-limit`.

## Judgment calls

The truth of each row is one author's reading of the law. These rows are the
ones a reader is most likely to dispute. A second checker's result for them
should be read with the note, and a row whose truth is corrected is corrected
in a change that says why, before any mechanism is judged against it.

| Fixture | The call |
| --- | --- |
| `glob-adapter-module` | Labelled a violation although the governed module uses none of the glob's names: its `use` path names the adapter module `adapters::policy`. `lawful-glob-root-unused` is lawful because its path names only the crate root. A checker that tracks used names and not import paths will pass both. |
| `alias-block-local-returned` | Labelled a violation, but the governed file writes no adapter name and no name bound to one, only a call. No checker that works from names can detect it. A crate boundary can. The same holds for the three `value-*` fixtures. |
| `cfg-twinned-module-files` | A violation only where `cfg(unix)` holds. On another platform the tree is lawful. |
| `cfg-test-module`, `cfg-twinned-globs`, `path-attribute-places-module` | Violations only under `cfg(test)`. The corpus treats a reach under any configuration as a violation, because the law governs test code. |
| `lawful-cfg-disabled-import` | Labelled lawful, because `#[cfg(any())]` compiles under no configuration. The rationale lists the same behaviour ("an import compiled for no configuration still counts") among the resolver's blind spots, and the resolver's report is recorded here as `falsely-reports`. A reader who holds that dead imports are debt would call this row a violation and the resolver right. |
| `associated-type-projection-on-core-type` | Filed under `associated-type-collision` although no name collides: the associated type is `Out`. It is there because it is the same construct, a projection, reaching an adapter type. |
| `lawful-associated-type-is-not-a-module-item` | Carried as the test wrote it. It does not compile for two reasons: the import of an associated type, which is the point, and `layout` implementing a trait `Port` that is not defined, which is incidental. |
| `path-one-file-two-branches` | One file is loaded by `store` and by `pipeline`. A report names the file, so the row cannot show that a checker read it on both branches. |
| `nested-child-names-parent-import`, `nested-child-inherits-by-super-glob` | Each holds two reaches, the parent's import and the child's use, because the construct cannot be written with one. A checker that reports only the parent still earns `detects`. `nested-child-super-super` isolates a reach written only in a child. |
| `adapter-module-undeclared` | Labelled `unclassifiable` although the tree compiles; the README explains why. |
| `lawful-governed-module-undeclared` | First recorded as `unclassifiable`, which followed the resolver's fixed list of modules and not the corpus's governed set. Review corrected it to lawful: the tree compiles and no governed module that remains uses an adapter item. |
| The five `include-*` fixtures in a governed module, and `include-reexported-by-ungoverned-module` | The spliced file's text is the governed module's text. `reached_from` names both the including file and the included file. |

## Review

The corpus had one independent review, on pull request #299. It read and
compiled all 94 fixtures then present, confirmed the resolver's record and
the mapping of the 60 carried tests, and found the defects that the laws for
governed-module coverage, carried fixtures, files named from the crate root
and file attribution now close. The ten fixtures added after it, and the
truth column as a whole, have not had a second independent review.
