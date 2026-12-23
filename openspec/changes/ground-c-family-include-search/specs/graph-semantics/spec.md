## ADDED Requirements

### Requirement: Translation-unit-scoped project header navigation

Codeweave MUST resolve supported literal C-family includes to the first admissible indexed header using source-relative and translation-unit-specific ordered search. It MUST NOT execute compilation commands, expose external paths or guess extensions.

#### Scenario: Different consumers use distinct headers with identical names
- **WHEN** two translation units have different ordered local include options
- **THEN** each records a source-located import to its own first visible header, consistent with a trusted compiler dependency observation.

#### Scenario: Eligibility changes without consumer edits
- **WHEN** configuration changes or a nearer unindexed, symlinked, or compiler-owned candidate obstructs a prior edge
- **THEN** sync retracts or retargets the relationship and agrees with a fresh index.

#### Scenario: No trustworthy search path
- **WHEN** search requires executing a repository command, guessing an extension or directory, or choosing among incompatible configurations
- **THEN** no resolved project-header edge is published from that evidence.
