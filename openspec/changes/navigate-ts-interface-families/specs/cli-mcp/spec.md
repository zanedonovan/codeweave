## ADDED Requirements

### Requirement: Explicit local interface-family declaration evidence

The revision-bound repository-local graph navigation adapter SHALL support a declaration-family query only by an exact admitted native interface signature identity.

#### Scenario: An admitted direct same-file indexed relation
- **WHEN** a selected indexed TypeScript interface signature has recorded direct same-file implements evidence
- **THEN** count distinct admitted owning class IDs and separately identify uniquely named direct nonstatic indexed members. Return bounded deterministic samples and explicit omitted or unqualified evidence counts.

#### Scenario: Unsupported or ambiguous input
- **WHEN** the signature identity, direct ownership, compiler authority, source relation proof or evidence budget does not qualify
- **THEN** refuse or omit unsupported evidence according to the bounded profile. Do not infer a class from its spelling.

#### Scenario: Preserve the local authority boundary
- **WHEN** the query is issued
- **THEN** preserve existing local revision/repository transport checks, read no source and publish no graph edges. Explain declaration-only evidence rather than runtime dispatch, signature compatibility or implementation completeness.
