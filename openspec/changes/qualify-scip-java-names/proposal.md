## Why

Java's current compiler overlay can bind a definition whose range is inside
a same-named enclosing declaration rather than on its declaration name.
The generic call fallback can also confuse a same-spelled compiler
occurrence with a source invocation. The compiler supplies valuable precise
identities; the source certificate must not invent corroborating evidence.

## What changes

Certify Java SCIP definitions only on uniquely anchored actual declaration
identifiers in a clean source CST, with a compatible extracted graph
row and terminal descriptor kind. Class, interface, annotation, enum,
ordinary method, field/constant and enum-member support is bounded by
actual compiler/tree/graph evidence. Explicit constructor definitions
require authentic observed compiler representation; unproved constructors,
locals, synthetic or unsupported definitions abstain. A Method occurrence
supports an ordinary source call only on the exact invoked identifier of a
method-invocation expression. Method references, field reads, type mentions,
imports and constructor syntax must not become guessed calls.

Complete compiler symbols, raw extraction, compiler ownership and other
language overlays remain unchanged. No new graph rows, runtime execution,
virtual dispatch proof, or new upstream parity denominator.
