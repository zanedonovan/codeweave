## ADDED Requirements
### Requirement: Qualified local receiver edges require a stable declaration and source site
A newly admitted receiver edge MUST be grounded in its actual caller, unique declaration, constructor or declared-type identity, and supported lexical shape. Heuristic evidence MUST NOT imply runtime execution.
#### Scenario: An ordinary local table object is constructed
- **WHEN** a module-local Lua table sets its own index, an explicit niladic factory returns a table with that metatable, and a stable local receiver calls a unique declared method
- **THEN** the graph includes the possible declaration-level call and preserves its observed source site
#### Scenario: The binding changes or lacks identity
- **WHEN** the local is rebound, metatable/factory/member has unsupported or mutable ownership, a namesake competes, or compiler evidence owns the site
- **THEN** the heuristic must not invent a replacement call
### Requirement: Grammar compatibility repair preserves source-visible syntax
Any new Kotlin terminal-member repair MUST certify an original-byte-aligned whole-file clean tree, preserving visible nodes and diagnostic reporting.
#### Scenario: A valid same-line member is represented with a missing hidden delimiter
- **WHEN** the actual compiler accepts the source and a narrowly certified control preserves all visible syntax
- **THEN** the extractor may admit the supported declaration; consumers use the certified scope rather than guessing through arbitrary errors
#### Scenario: A different parse error occurs
- **WHEN** source has an unsupported malformed body or the control changes visible syntax
- **THEN** the run must retain its previous snapshot on failure
