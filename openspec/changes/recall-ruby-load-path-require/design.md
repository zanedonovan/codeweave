# Design

## Approach

The pinned original emits a slash-containing Ruby require as a path-like unresolved import, first choosing an exact file path and then a suffix (`src/extraction/tree-sitter.ts` and `src/resolution/name-matcher.ts`). Reuse the native dependency scan and existing graph import relation to avoid new raw extraction, resolver, schema or runtime changes. Track plain requires separately from the already source-proven relative loader and mixin inputs. Build a map only for suffixes actually requested in admitted Ruby sources so resolution does not scan all files for every import. Refresh the derivation version to invalidate stale published graphs.

## Alternatives

Copying the full generic name matcher would broaden unrelated semantics and introduce the original proximity tiebreaker and basename-only fallback into an otherwise bounded native loader. Those candidates cannot establish the configured Ruby load path, so abstain when more than one suffix exists or a bare basename is all the evidence. Executing Ruby to discover actual paths is outside static analysis and not required for the pinned fixture.

## Failure and trust boundaries

Only an ordinary literal at a direct top-level loader prefix can supply a candidate. Reject dynamic or malformed values, external/bare names, traversal, missing, same-file, conflicting case identities, and compiler-owned endpoints. Shadow detection is separate for plain and relative paths. No filesystem/package/runtime resolution, source retention, inferred method calls, or expansion of mixin proofs. All relations retain `runtimeVerified: false` and heuristic provenance. New admitted files or deletion may change uniqueness; the normal derivation/publication flow recomputes the relation from current source.
