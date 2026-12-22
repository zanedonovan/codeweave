## Context

Oracle: original resolution.test.ts:4536–4741 (entire Pascal describe, eight bodies) and :4043 (invalid Go). Compare the actual published graph, not reconstructed test expectations.

## Goals / Non-Goals

Use lexical CST scope, declared concrete class/struct and unique method declaration. Support same-unit static factory, constructor, guarded cast, directly typed variable, and bare statement form in Pascal. For Go, bind a direct function call returning a typed first slot and error second slot on :=, not tuple-chain expressions. Whole-program type checking, dynamic/indirect calls, overload disambiguation, remote services, and proof that a call actually ran are non-goals.

## Decisions

Only graph-backed owner and destination and source-proven role. Do not equate name/arity alone with declared receiver identity. Withhold on ambiguous binders, unsupported shadowing/conditional scope, receiver properties, file compiler coverage or unresolved types. Use the existing revision epoch so warm rebuilds replace derived edges atomically.

## Risks / Trade-offs

Conservative omitted valid edges are preferable to guessed targets. Record invalid original fixture expectations and genuinely corrected programs separately; do not lower an acceptance denominator.
