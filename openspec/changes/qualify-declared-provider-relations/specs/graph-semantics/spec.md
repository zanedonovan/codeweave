## ADDED Requirements
### Requirement: Source-declared providers are distinct from executable dispatch
A declaration-level dependency MUST require source-backed identity and relation evidence; it MUST NOT invent a runtime call.
#### Scenario: Common source explicitly refers to an expect declaration
- **WHEN** a unique expect declaration belongs to the same conventional common source root and a compatible actual declaration belongs to a supported sibling platform source set
- **THEN** the common import targets the expect declaration, and a declaration-level bridge supports impact navigation with platform runtime unverified
#### Scenario: Nominal provider identity is incomplete
- **WHEN** declaration roots, modifiers, signatures, source imports, or compiler ownership conflict
- **THEN** no heuristic pairing is invented
#### Scenario: A static field is read
- **WHEN** the actual scoped Java class and accessible static field declaration are uniquely supported
- **THEN** the graph preserves a source reference rather than a fabricated call
#### Scenario: A package interface variable is explicitly assigned
- **WHEN** the Go source directly assigns a concrete literal with a compatible declared method set to the unique package variable
- **THEN** a declaration-level binding dependency may be navigated with the actual assignment evidence, not an invented invocation
