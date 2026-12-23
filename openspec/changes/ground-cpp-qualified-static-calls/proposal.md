## Why
Upstream resolution.test.ts:2809 defines a public static member inside a namespace and calls it from a second translation unit. Native extraction already stores the qualified out-of-line method, but its caller is absent.

## What Changes
Join a bounded source-level class declaration, definition, and explicitly qualified aggregate-literal call through the same directly included project header. Preserve uncertain and compiler-owned cases as unresolved; do not introduce a compiler dependency or a general C++ overload resolver.

## Impact
Local C++ AST graph navigation only, no new API, storage schema or source retention.
