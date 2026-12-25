## ADDED Requirements

### Requirement: Qualify an explicit ArkUI literal page-source target

The indexer SHALL publish a heuristic possible page-source relationship only when the exact captured ordinary method invokes the direct literal `@ohos.router` default binding with a supported literal `pushUrl` object, and the exact admitted same-module standard path owns one unique directly declared `@Entry @Component` page. It MUST NOT infer a deployed route, registration, runtime call, or a target from a global name or path suffix.

#### Scenario: Explicit page-source navigation

- **WHEN** a directly owned ordinary page method and exact target page satisfy the bounded literal, ownership, held source and alias-absence certificate
- **THEN** the graph SHALL expose `possible_page_source_target` at the actual call's UTF-16 coordinate, with heuristic provenance, runtimeVerified false and registrationVerified false, without synthesizing a direct call or resolving the original ordinary call observation.

#### Scenario: Unproved page, provider or module authority

- **WHEN** a target is missing, omitted, covered by SCIP, outside the exact module, ambiguous, or lacks direct ownership, or a call uses an alias, dynamic URL, spread, duplicate keys, computed/optional access or unproved provider binding, or relevant configuration/authority is present or uncertain
- **THEN** the new source-only certificate MUST abstain rather than guess a runtime target. Presence of any listed configuration marker remains outside this profile.

#### Scenario: Revise source and absence evidence

- **WHEN** admitted source or the bounded alias-absence certificate changes
- **THEN** the full index SHALL retract stale hints, preserve raw extraction observations, agree with a fresh index, and reject changed selected held source or metadata identities before no-op or publication.
