# Qualify named Go and Rust factory-chain call sites

## Why
The frozen `.71` graph misses a Go value-returning factory's legal promoted pointer method when the actual embedding path contains an embedded pointer. It also emits `scoped-factory-result` member edges for named Go/Rust chains with omitted required factory or member arguments. Both behaviors are observable on inert source fixtures in the real SQLite archive and public navigation.

## What changes
- Require the observed two-part call site to agree with the supported declared factory and member argument arities, including exact ordinary grouped parameters and Rust receiver exclusion.
- Preserve the pointer promotion route in Go method lookup instead of merely erasing each embedded pointer into a type name; decline ambiguous, unsupported and non-addressable paths.
- Preserve existing source scope, unique declaration, cycle, import, shadow and SCIP guards. Do not execute repository code or infer a general language type system.

## Impact
Capability `graph-semantics`; existing named factory resolver and its integration tests. Fixed prior nine original tests (14 static expectations) remain the same denominator, including intentionally compiler-invalid Go tuple test #4043. Compiler controls use only pinned inert fixture bytes and already retained installed local toolchains. No remote dependencies at runtime.
