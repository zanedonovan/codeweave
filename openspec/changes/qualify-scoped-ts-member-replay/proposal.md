## Why
A static method declaration alone is not a static call. Rejecting that declaration broke scoped edits to a provider whose only consumers are instance calls.
## What Changes
Qualify the scoped replay boundary using the same source-certified caller, class, signature and module identities as full TypeScript navigation. Keep actual static-call construction outside the closed ordinary-module replay.
## Capabilities
### Modified Capabilities
- graph-semantics: distinguish inert static declarations from a source-proven static invocation in scoped reconciliation.
## Impact
Local JS/TS scoped indexing, private epoch-versioned evidence and public CLI regression tests. No new dependencies or external execution.
