## Why

Ruby extraction retains explicit mixin sites and local file imports, but a separate admitted module declaration is not linked to its importing class. Navigation should expose these direct source relationships without guessing Ruby's runtime load path or dispatch.

## What Changes

- Qualify ordinary top-level `include`, `prepend` and `extend` declaration relations using an exact admitted literal `require_relative` provider.
- Publish heuristic `implements` edges with exact source coordinates and non-runtime provenance; retain the mixin operation in source-relation evidence.
- Withhold ambiguous, unproved, dynamically loaded or compiler-covered participants; preserve existing file import and native dispatch behavior.
- Re-derive native graph facts on the new derivation version.

## Impact

Graph semantics, local Ruby dependency evidence and ordinary index publication. No new filesystem authority, runtime execution, API shape, global original-parity score or token-saving claim.
