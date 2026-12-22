## ADDED Requirements

### Requirement: Ground Scala and PHP factory navigation in declarations
The index MUST NOT resolve a result member by its name alone. It SHALL preserve the actual call site and distinguish a static declaration from observed execution.

#### Scenario: Explicit return type or source-backed constructor
- **WHEN** a unique unshadowed Scala object provides a local typed factory, an actual case class provides its unambiguous apply constructor, or a uniquely scoped PHP class provides a public static factory returning exactly self
- **THEN** attach a heuristic call edge to the supported local result member (including an unambiguous Scala trait implementation) only when caller, receiver, arguments and member have suitable source evidence.

#### Scenario: Missing authority or stale source
- **WHEN** a candidate relies on uncertain scope, visibility, duplicate identity, unknown Scala dialect, compiler-covered endpoints, or removed source evidence
- **THEN** omit or remove the inferred edge rather than substitute an unrelated target; preserve any authoritative compiler edges.
