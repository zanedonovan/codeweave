## ADDED Requirements
### Requirement: Describe the configured repository selector without increasing authority
A serving endpoint SHALL advertise projectPath only when the operator explicitly bound a root and repo; initialization SHALL give repository selection guidance without listing IDs, paths, or disabled tools.
#### Scenario: An unbound client supplies a path
- **WHEN** a caller supplies a projectPath to a server without a bound root
- **THEN** the request is rejected without opening a checkout, searching nested directories or publishing an index.
#### Scenario: A bound client selects a subdirectory
- **WHEN** a caller supplies a lexical descendant of the configured root
- **THEN** it selects only the configured repo; an outside path or mismatched repo is refused.
### Requirement: Accurate bounded argument feedback
The MCP catalog SHALL distinguish nonblank text from the allowed empty files root and describe the 4096 UTF-8 byte maximum without conflating it with JSON Schema character length. Validation MUST NOT echo untrusted values or unknown field names.
#### Scenario: An accepted length in characters exceeds the encoded byte limit
- **WHEN** a caller passes fewer than 4096 Unicode characters but more than 4096 encoded bytes
- **THEN** validation returns a protocol invalid-params error with the byte limit before any graph work.
