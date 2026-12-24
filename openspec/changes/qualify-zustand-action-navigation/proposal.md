# Qualify source-local Zustand action navigation

## Why
The pinned original `object-literal-methods.test.ts:140` is a real two-file Zustand store. Exact prior `.72` indexing materializes both action declarations but misses `loginFlow → fetchUser` (a destructured result of the imported store's `getState()`) and `hardReset → reset` (a direct `getState().reset()` call). `fetchUser → reset` inside the initializer is currently only a generic same-file name match, not a certificate of the lexical Zustand getter. The source-qualified action owner is actionable for callers and impact.

## What changes
- Prove a bounded exported store's exact named Zustand `create` import, nearest recognized package declaration, ordinary returned action object and unique source action declarations. Distinguish imported store values and lexical constructor getter from unrelated same-named functions.
- Recognize exact stable imported-store niladic `getState()` chains, ordinary immutable local destructuring followed by a direct call, and a direct in-action call through the initializer's lexical `get` parameter. Preserve the observed call site and label the member relationship a possible source dispatch, not actual execution.
- Decline unknown authority, duplicate/noncallable keys, ambiguous, shadowed, escaped, mutated or unsupported store/getter bindings, unsupported calls/arity and compiler-owned endpoints. Do not recover a target by bare name from a managed uncertain site.

Capability `graph-semantics`; existing `frontend_stores` integration with narrow held manifest evidence; no new runtime SDK dependency, no package scripts or external build/runtime in Codeweave. Replay the fixed fifteen prior frontend-store declarations (53 expectations); unresolved literal Vuex import remains red.
