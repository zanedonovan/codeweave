# Qualify a bounded Go variadic factory/member declaration

## Why

The previous named `Factory().member` source proof rejected every variadic Go declaration. Two retained P29 authored, compiler-valid cases (`go-variadic-factory`, `go-variadic-member`) had exact Go compiler and go/types selection `W::Work` but no qualified member edge in the accepted .72 graph. A scoped reproduction on the old CLI with the same relevant factory source confirmed both omissions, preserved the ordinary fixed-arity positive, and withheld both missing-argument negatives. This is a source-navigation gap, not an original-suite or runtime failure count.

## What changes

- Support one restricted declared Go variadic tail: a final single named parameter with a simple `type_identifier` element and a fully syntax-attested named prefix. Keep a minimum fixed-prefix count, and require the existing directly observed ordinary argument lists to satisfy their respective declared counts. Parser-opaque grouped declarations remain withheld.
- Retain all source site, owner, nearest-member/embedding, ambiguity, opacity, pointer and SCIP authority guards. Keep Rust, function-literal origin restrictions, fixed counts and argument expression recognition unchanged; no tuple/ellipsis expansion, generics or parameter type-checking claim.
- Invalidate old derived caches once through the coordinated derivation epoch; prove same-input old-to-new publication, fresh/warm equality, old pinned reader and repeat no-op. No new upstream raw credit or full31 repeat.

## Impact

Only the existing factory-chain declaration arity helper and its resolver consumers, the shared derivation epoch, and focused authored tests/verification. No schema, new relation kind, runtime execution or SDK/CLI surface change.
