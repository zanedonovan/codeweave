## Why
A source-declared Java class explicitly implementing an interface can be a valid navigation candidate even when its class declaration carries a Spring stereotype. The present niladic-only bridge rejects all such annotations and ordinary parameterized contracts. This can hide genuine implementation dependencies from source impact analysis without improving runtime soundness.

## What Changes
- Admit a bounded set of exact Spring stereotype annotation spellings on otherwise eligible explicit Java implementation declarations, while vetoing counterfeit, shadowed, ambiguous or unknown annotation authority.
- Match complete, ordinary explicit interface contracts by exact ordered nominal fixed-arity method signatures and source-owned method identities, rather than only unambiguous method names with no parameters.
- Preserve the existing declaration-to-implementation relation as a qualified possible-virtual navigation candidate, never a direct invocation or a claim about a loaded Spring bean.

## Capabilities
### Modified Capabilities
- graph-semantics: source-certified declared interface implementation navigation for qualified annotations and ordinary signatures.

## Impact
Local Java AST declaration analysis and derived index revision. No source execution, annotation processor invocation, Spring container, Maven/Gradle evaluation, SDK download or compiler invocation in production. Existing compiler-authoritative SCIP overlay remains separate.
