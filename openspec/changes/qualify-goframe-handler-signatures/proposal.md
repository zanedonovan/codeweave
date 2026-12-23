## Why
A reflective GoFrame controller may contain a private method with the same request parameter as a route or an exported method with a return signature that the actual binder rejects. Those methods should not become possible route-handler targets merely because their inputs match. A compiler-covered competitor must not make an otherwise ambiguous source target unique.

## What Changes
Qualify possible handler targets by a bounded direct Go declaration signature and same-module request identity. Recognize direct, unique tagged Meta fields without imposing arbitrary first-field ordering. Preserve declaration IDs, compiler precedence and uncertainty; no server or binding execution inferred.

## Capabilities
### Modified Capabilities
- graph-semantics: source-qualified potential GoFrame route handlers.

## Impact
Local GoFrame graph derivation, Rust integration tests, original full-body verification and selected guard mutations. No new MCP permission, service, network or deployment.
