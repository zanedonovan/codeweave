## ADDED Requirements

### Requirement: Explicit local multi-repository aliases

Local stdio MCP MAY accept an operator-configured bounded map of exact absolute lexical paths to already published repository IDs in an explicitly specified archive. Alias selection SHALL use the normal authorized indexed query in one cancellable read view, checking publication without opening the mapped path or any caller path. No alias SHALL implicitly grant checkout, repository discovery, source retention or remote authority.

#### Scenario: Explicit alias selects one published repository

- **WHEN** an authorized ordinary query names an exact configured alias, with no repository argument or a matching repository argument
- **THEN** it returns only the selected repository's indexed evidence and revision and respects source retention, even when the path does not exist.

#### Scenario: Invalid map or selector

- **WHEN** configuration exceeds its bounds, contains invalid, duplicate or overlapping paths or a non-published repository, or a request supplies a foreign, non-exact or conflicting alias selector
- **THEN** configuration or the request is refused without accessing any alias path.

#### Scenario: Independent selection profiles

- **WHEN** aliases are not enabled, an ordinary query omits its alias, an explicit fixed checkout is requested, or a caller requests local exact-revision navigation or remote MCP
- **THEN** the existing respective repository selection and authority rules are unchanged; alias configuration cannot be combined with the fixed-root profile.

#### Scenario: Publication revoked

- **WHEN** an alias target is cleared or removed after startup
- **THEN** its alias query refuses the unpublished target rather than silently selecting another repository.
