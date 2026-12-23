## ADDED Requirements
### Requirement: Dynamic sites do not certify targets
The query service MUST distinguish a possible dynamic-dispatch site from a graph edge.
#### Scenario: Explicit syntax in an unconnected symbol
- **WHEN** a scoped, retained source body contains a supported dynamic expression and no known complete path connects the named symbols
- **THEN** a bounded diagnostic may identify its actual source line and literal key or mark the key unknown, without publishing any edge
#### Scenario: No permitted complete source
- **WHEN** permitted source is absent or clipped, or the source owner is indeterminate
- **THEN** the query SHALL NOT read a checkout or publish a guessed dispatch target
### Requirement: Bind SCIP methods by exact compiler identity
The index MUST retain the full compiler symbol as the primary identity when a method follows a type-parameter descriptor.
#### Scenario: Identically named methods on distinct implementations
- **WHEN** precise compiler occurrence ranges and complete, separate identities bind the two declarations
- **THEN** qualified edges select the respective definition, and an upgraded archive agrees with fresh indexing of the same input
