## Why

Published Spring configuration declaration nodes currently use the ordinary `constant:` ID namespace, although consumers of the pinned reference distinguish generated `@Value` and `@ConfigurationProperties` declarations by their synthetic prefixes. The source-backed bindings must retain their exact graph identities and provenance across all stored and public surfaces.

## What changes

- Publish the generated declaration nodes with the `spring-value:` and `spring-cp:` prefixes while preserving the existing bounded digest, kind, evidence and source sites.
- Advance the derivation so the next sync republishes the generated node identities and incident edges atomically. No old-ID alias, ordinary extractor ID changes or new binding authority.

## Impact

A generated Spring configuration node ID changes across the next published repository revision. Old archives remain readable. Clients must treat node IDs as repository-and-revision scoped and reacquire changed declarations. No runtime, broader relaxed binding, reference digest equivalence, or unchanged-original raw gain before actual observation.
