## Why

The declared local Rust resolver currently skips lifetime-parameterized inherent implementation bodies, including explicit crate-root free-function calls that require no receiver-type resolution.

Eleven source-qualified occurrences are missing in a pinned public Rust codebase; this change adds a narrow reusable static binding path rather than guessing by member name.

## What Changes

- Admit only an exact single unbounded lifetime inherent implementation with its corresponding bare owner type and lifetime argument, and an exact source method and raw call occurrence.
- Resolve explicitly spelled keyword-root `crate::` ordinary free-function calls through a unique declared local module path, exact arity, visibility and physical module-name evidence.
- Abstain for type parameters, trait implementations, aliases/re-exports, associated and bare calls, turbofish, conditional/opaque or unsupported source, ambiguous/covered module paths.

## Capabilities

- Modified: graph-semantics

## Impact

New source-derived static navigation for the supported lifetime-only profile. No build execution, runtime verification, generic fallback, external dependency inference, or direct-call semantic certification.
