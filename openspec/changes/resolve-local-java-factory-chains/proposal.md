## Why
The measured resolution.test.ts suite found four source-supported misses for Java: direct and argument-taking named static factories and methods inherited from a superclass or via an interface default. The native graph already stores declaration and reference sites but does not bind the typed outer call.

## What Changes
Resolve a narrow, source-local Java form using CST and declared return types. No Java execution, project classpath or guessed bare-name global matches.

## Capabilities
### New Capabilities
- None.
### Modified Capabilities
- `graph-semantics`: evidence-scoped Java static factory/member binding.
## Impact
Local Rust indexing and warm paths; no external service. No promise of Java overload resolution or concrete runtime dispatch.
