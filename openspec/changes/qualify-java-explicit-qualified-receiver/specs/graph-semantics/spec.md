## ADDED Requirements

### Requirement: Explicit fully-qualified Java receiver source navigation

The graph MUST support a bounded exactly qualified Java receiver type on the existing supported parameter or instance field profiles using actual type reference evidence, not inferred imports.

#### Scenario: Explicit qualified source type with unrelated decoy
- **WHEN** a canonical qualified parameter or constructor-assigned field type has exact raw type segments at its source owners, no visible or competing type prefix, a unique admitted top-level provider and matching supported public member
- **THEN** the graph MUST publish only the possible declaration-level call to that exact provider at the natural raw call coordinate, without altering the raw type/import/call facts or claiming runtime verification.

#### Scenario: Qualified type prefix ambiguity or absent source proof
- **WHEN** a first or intermediate qualifier could denote a competing admitted type, a relevant source anchor or raw type segment is missing, syntax is unsupported, or compiler authority conflicts
- **THEN** the graph MUST abstain and retract stale links; fresh and restored graphs must agree, with no fabricated import or fallback to an unrelated terminal name.
