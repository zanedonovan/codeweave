## ADDED Requirements
### Requirement: Explicit standalone Luau relative sibling module source navigation
The graph MUST publish a possible source target only from a supported direct canonical literal require and an exact uniquely held admitted sibling `.luau` in the bounded standalone profile.
#### Scenario: Direct relative require with a unique sibling
- **WHEN** a supported local direct `require("./helper")` has a natural file-owned canonical import and exact admitted sibling `helper.luau`, with complete held source and deterministic absence of competing paths and project markers
- **THEN** the source file links to that file at the raw import coordinate with `possible_module_source_target` and runtime verification false, without changing ordinary raw reference resolution.
#### Scenario: Unsupported or changed authority
- **WHEN** a source, target or ancestor is unsafe, a competitor or project marker exists (even if omitted from indexed sources), source identity changes, syntax/load authority is unproved or SCIP covers either endpoint
- **THEN** the graph MUST abstain and stale evidence must retract; warm/fresh and no-op publication agree. No runtime or original parity credit is implied.
