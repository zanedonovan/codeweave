## Implementation

- [x] Bind a preceding, non-exported `const` object once to its module's collection. Implementation and original fixtures: `eb83502`.
- [x] Require a proven action-context receiver and a unique callable target; include possible-dispatch evidence and a source anchor. Root scope is not guessed from a file name or mutation string.
- [x] Verify same-name files, shadowing, reassignment, accessor/duplicate targets, root flags (including JavaScript spread), deletion/rebinding and SCIP precedence in `crates/indexer/tests/vuex_collections.rs`. Existing cross-file/RTK tests remain green.

## Verification

- [x] Original fixture: `original_vuex_pinia_body_has_eight_functions_plus_the_real_import_and_local_mutation` verifies eight named functions, direct imported call and local mutation; its second literal checks a plain commands file does not create store functions.
- [x] Explicit owner and refusal cases: `direct_and_renamed_context_destructuring_and_explicit_descriptor_fields_are_supported`, `shadowed_context_root_requests_duplicates_escapes_and_accessor_do_not_become_local_calls`, `compiler_owned_store_source_keeps_its_authoritative_fact_set`.
- [x] Lifecycle and cross-file boundary: `two_files_share_method_spellings_not_binding_and_reindex_retracts_deleted_handler`; supplemental `registered_root_maps_are_wired_to_the_imported_store_not_to_an_unrelated_module` (`bf27050`).
- [x] Repeat via three actual CLI binaries (upstream pin, prior `e75ebbb`, candidate) on six projects. Exact natural endpoint/range matches and raw controls: `verification/vuex_collections/observed.json` (`702d2a7`). Real Vuex 4.1.0 confirms the literal dispatch changes only module state; using a spread root option changes only root state.
- [x] Independent read-only source review accepted the spread-argument fix and its runtime witness, then the additional root-store test. Limitations and commands: `verification/vuex_collections/README.md`.
- [x] Record seven selected semantic faults; 7/7 killed, zero survived. See targeted harness and receipt in `verification/vuex_collections/{mutate.py,mutations.json}` (not a whole-project mutation score).
- [x] Validate active change with OpenSpec 2.4.2: `openspec validate qualify-vuex-local-dispatch --strict`.
- [ ] Wait for independent executable acceptance on the integrated revision; archive/merge into canonical `graph-semantics` only after that gate. Scope-specific approval is not full upstream parity or release approval.
