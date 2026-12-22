## Inputs and proof boundary

- Original extracted files: `crates/indexer/tests/fixtures/vuex_collections/{store,plain}.json`, direct literals from `vue-store-extraction.test.ts` at upstream revision `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`.
- Start at the published Vuex module-shaped object or the actual imported Vuex factory. A referenced collection must be a preceding, top-level, non-exported `const` bound to an object literal in this file. Count declaration and use so escaped/reused objects fail closed; this deliberately loses recall on harmless extra reads.
- Require the action's first parameter to establish its context or commit alias. Calls must use the unchanged binding, literal key and the unique callable mutation of the same module. Root flags, spreads, ambiguous/repeated keys and dynamic or shadowed bindings are not reasons to guess.
- Expose an index navigation edge tagged `vuex-dispatch` with a possible-dispatch description, operation, and source evidence. A descriptor without a consuming store is not proof of installation. Cross-file dispatch still requires the explicit imported store and module map, not matching names.
- Preserve exact source/target ranges, warm reindex, and the authority of SCIP documents. No new executable user-code loading; runtime tests, when used, run separate fixed fixtures.

## Alternatives and risks

Searching every mutation by name mixes modules. Evaluating JS/TS or app code during indexing adds external side effects. Exhaustive JS alias, accessor, bundler and Vuex dynamic/plugin semantics are not covered by this proof. Existing published function nodes are reused; this does not add blanket extraction of ordinary non-exported objects.
