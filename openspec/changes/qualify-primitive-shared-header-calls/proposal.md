## Why
Ordinary cross-translation-unit C and C++ calls with direct shared-header prototypes and primitive signatures are currently outside the narrow string-returning free-function source proof. The source relationship is useful for navigation without guessing a target from its spelling.

## What Changes
Support bounded ordinary `int` and `void` signatures, fixed `int` parameters and direct niladic callers whose literal argument and expected result types agree exactly with a single definition and an admitted shared header. Keep the existing string-return profile unchanged and preserve conservative exclusions for unproved scopes, signatures and compiler authority.

## Capabilities

### Modified Capabilities
- graph-semantics: source-declared C-family primitive calls through a shared admitted header.

## Impact
Indexer import evidence, focused source and persisted-index tests. No compiler execution by the product, no inferred callback tables, no generic name fallback, no claims about runtime dispatch or original parity from synthetic controls.
