## ADDED Requirements
### Requirement: Qualify MyBatis SQL fragment inclusion by source database selector
A local mapper include SHALL denote a source-level reference only when compatible selector, scope, namespace, statement and fragment declarations support its endpoint.
#### Scenario: Explicit vendor with a unique matching alternative
- **WHEN** a MyBatis statement or SQL fragment tagged for one literal databaseId includes a literal source fragment with a unique alternative for that same vendor
- **THEN** the graph SHALL reference that alternative rather than the default or another vendor; when no exact alternative exists it MAY reference a unique default.
#### Scenario: Unknown, ambiguous, or incompatible provider
- **WHEN** the only potential target is for a different vendor, or a dynamic selector, contested declaration, compiler-owned endpoint or unknown deployment vendor prevents a unique supported selection
- **THEN** the high-level source graph SHALL NOT present an unconditional resolved include; distinct declarations SHALL remain available for inspection.
#### Scenario: Synchronization of an unchanged and edited project
- **WHEN** a source selector changes or its target is removed and restored
- **THEN** the published graph SHALL retract or restore its include like a fresh index, preserve unrelated declaration IDs, and repeat as a no-op on unchanged input; no DB execution or deployment SHALL be implied.
