## ADDED Requirements

### Requirement: Explicit ArkUI state write render boundary navigation

Normal ArkTS indexing SHALL publish a heuristic possible_render_impact relation for a proved direct ordinary state write in a uniquely anchored, literally annotated component with an ordinary niladic build. Persisted facts SHALL retain exact write coordinates, state, operation and static provenance. Public typed navigation SHALL expose kind and site, not arbitrary metadata. Runtime rendering or scheduling MUST NOT be claimed.

#### Scenario: Explicit assignment or ordinary array push

- **WHEN** a proved direct ordinary method assigns a compatible primitive literal to directly declared state or pushes its single proved string parameter to directly declared string-array state
- **THEN** publish the exact write-to-build relation with operation and state identity, and do not synthesize a call.

#### Scenario: Unproved receiver or state shape

- **WHEN** annotation, component, declaration, receiver or required write authority is absent, ambiguous, shadowed, covered, unsupported or contains an unproved mutable array escape or write
- **THEN** withhold the affected relation rather than infer runtime dispatch or alias behavior.

#### Scenario: Relationship navigation and retraction

- **WHEN** the graph is queried for build impact or reindexed after its qualifying write/declaration disappears
- **THEN** static impact MAY include the qualified relationship while ordinary call traversal excludes it; warm indexing SHALL retract invalidated facts consistently with a fresh normal index.
