## ADDED Requirements
### Requirement: Declared Kotlin actual typealias provider navigation
A source-level Kotlin actual typealias relation MUST require exact local compatible declaration and source-set identity and MUST NOT be manufactured from an external classpath or an unverified type name.
#### Scenario: An actual alias names a uniquely declared compatible local class
- **WHEN** an ordinary common expect class has a uniquely anchored actual typealias and a compatible accessible local class in a supported sibling platform source set
- **THEN** the graph preserves declaration references from the common expect to the alias and the alias to its concrete source provider, supporting impact without representing either relationship as a call
#### Scenario: A target declaration or role is unsupported or ambiguous
- **WHEN** scope, visibility, signature, alias resolution, competing declaration or compiler ownership invalidates the proof
- **THEN** the heuristic declaration bridge is withheld or retracted and warm publication agrees with a fresh index
