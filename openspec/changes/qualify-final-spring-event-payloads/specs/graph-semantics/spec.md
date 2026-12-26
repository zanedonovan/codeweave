## ADDED Requirements

### Requirement: Declared final-class Spring payload navigation
The source event bridge SHALL admit an explicitly imported or qualified concrete final Java class from a direct typed parameter or a preceding directly initialized final local only when the exact publisher occurrence, unique admitted declaration, source root, project scope and listener contract agree. The candidate SHALL remain heuristic and explicitly unverified for registration and delivery.

#### Scenario: An exact final payload reaches multiple declared listeners
- **WHEN** a publisher has an exact source-certified typed payload and matching independently admitted annotation, transactional or legacy listeners
- **THEN** the graph SHALL expose the existing static event relation with payload evidence at the actual call site without asserting runtime execution.

#### Scenario: Source authority is insufficient
- **WHEN** the payload is non-final, indirect, ambiguous, shadowed, foreign, omitted or compiler-owned, or its graph identity is missing
- **THEN** the new typed payload profile SHALL withhold the corresponding relation without weakening existing inline or compiler behavior.
