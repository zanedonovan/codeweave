## ADDED Requirements

### Requirement: Curated explore accounting
The existing explore surfaces SHALL charge displayed numbered source against a per-file allowance keyed by repo and path, SHALL preserve the full compact UTF-8 ceiling, and SHALL report the numbers of returned declarations, distinct returned files and distinct files with nonempty shown code after pruning and adaptive presentation.

#### Scenario: Repeated same-file hits
- **WHEN** several selected declarations have large overlapping retained bodies
- **THEN** their combined displayed bytes do not exceed that file's allowance and lower-ranked declarations can remain as metadata without text.

#### Scenario: Output pruning or unavailable source
- **WHEN** pruning, protected configuration, absent retention, or adaptive substitution removes source
- **THEN** no absent body contributes to source-file counts, surviving file identities and declaration counts match the actual reply, and no new checkout read or grant is used.

#### Scenario: An indexed Redux thunk dispatches another thunk
- **WHEN** a published static edge has the Redux Toolkit publisher's tag and exact endpoints and coordinates
- **THEN** exploration identifies the dispatch qualifier on that site without turning a matching name, direct call or unqualified historical edge into Redux evidence.
