## Why

Source-level Vuex action navigation currently handles inline collections but misses a namespaced module whose default export references local `const actions` and `const mutations`. A spelling-only repair would join unrelated stores and commands. The pinned project `vue-store-extraction.test.ts` supplies both a real module-shaped export and a plain-object counterexample.

## What Changes

Resolve single-owner collection literals inside the same source file, recognize action-context-bound literal commits, and annotate the result as possible handler dispatch rather than a direct or observed runtime call. Keep explicit registration/import proof for cross-file store dispatch. Reject weak or ambiguous evidence without changing stored primary source or compiler-owned facts.

## Impact

Only derived frontend graph relationships and their tests/evidence change. No external service, Vue runtime, database schema, or configuration is required for indexing. Runtime verification in development is separate and optional for installation. No changes to Pinia or RTK semantics are intended.
