## ADDED Requirements

### Requirement: Explicit local Ruby mixin declaration navigation

Normal indexing SHALL publish heuristic implements edges for direct ordinary Ruby class mixin sites only with a unique admitted literal require-relative provider and module declaration. Source evidence SHALL record site coordinates, operation and runtimeVerified false; the persisted graph SHALL preserve kind, coordinates and heuristic provenance.

#### Scenario: Explicit admitted relative module

- **WHEN** a simple top-level class directly includes, prepends or extends one ordinary constant exported by a uniquely admitted direct literal relative provider
- **THEN** publish the exact class-to-module relation with static provenance and preserve existing file imports.

#### Scenario: Ambiguous or unproved load or declaration

- **WHEN** the participating source is invalid, unsupported, covered, dynamic, shadowed, ambiguous, missing or lacks exact direct provider and declaration evidence
- **THEN** withhold the new relation without guessing a load path, global name fallback or runtime dispatch.

#### Scenario: Provider changes between indexes

- **WHEN** the admitted provider is removed, renamed, excluded or changed into an ambiguous declaration
- **THEN** warm normal indexing SHALL retract or retarget affected qualified relations consistently with a fresh index.
