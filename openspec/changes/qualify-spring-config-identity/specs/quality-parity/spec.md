## ADDED Requirements

### Requirement: Namespaced generated Spring configuration declaration identities
An admitted derived Spring configuration declaration MUST use the `spring-value:` or `spring-cp:` namespace according to its existing annotation kind. Its existing full bounded digest, constant node kind, source coordinates, metadata, generated relation semantics and authority MUST be conserved. Ordinary extractor and SCIP identities MUST NOT change.

#### Scenario: An existing archive is refreshed
- **WHEN** a previously published archive with the old generated constant ID namespace is read or reindexed
- **THEN** the old revision remains readable before refresh, while refresh publishes the new generated ID namespaces and all incident endpoints together at a new revision with no old-ID alias. Pinned readers retain their earlier revision; exact old IDs MUST NOT acquire a different current target.

#### Scenario: Same-name or same-line bindings are indexed
- **WHEN** existing source authority admits distinct generated annotation declarations with equal keys at different sites or tags
- **THEN** the full existing distinct site digests MUST be retained. Raw extraction, ordinary IDs, compiler authority, existing placeholder and binding rules MUST remain unchanged; missing authority MUST NOT be invented.
