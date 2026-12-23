## ADDED Requirements
### Requirement: Show graph-guided lexical uses without inventing calls
A symbol-use query SHALL select a repository and revision, distinguish multiple definitions and only search available approved-for-display retained source from bounded candidate files. It SHALL make truncation or withholding explicit and SHALL NOT expose a new default MCP tool.
#### Scenario: An actual mention in a graph-related file
- **WHEN** a caller file contains both the requested identifier and a longer different identifier
- **THEN** the matching identifier line is reported with bounded surrounding lines; a lexical match does not assert an invocation.
#### Scenario: Paging and authority
- **WHEN** a subsequent page requests a stale revision or a nonlocal file, or source was withheld or never retained
- **THEN** the reader does not return another revision's page or consult a checkout, and indicates the refusal or source disposition.
