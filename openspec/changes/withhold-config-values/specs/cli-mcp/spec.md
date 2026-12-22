## ADDED Requirements

### Requirement: High-level navigation withholds configuration values

Node and explore SHALL NOT emit verbatim config source lines from YAML or Java properties in results, including the explicit local checkout compatibility profile. They SHALL distinguish withheld protected bytes from unretained source and preserve structural results where known. Snapshot tools MUST NOT silently become live filesystem readers.

#### Scenario: A query follows a config key from code
- **WHEN** an agent opens the file or a key by qualified name, bare name, or a filename hint, or explores its neighbors
- **THEN** config key identities may appear, but config values must not appear through source slices or a fallback to local bytes

#### Scenario: The local working file changes after indexing
- **WHEN** an MCP reader requests a symbol whose source ranges are from a published revision
- **THEN** it gets only compatible retained bytes from that same revision or an explicit absence; it does not apply the old ranges to the working file

#### Scenario: The operator chooses explicit local display
- **WHEN** an unretained ordinary file is opened with an explicitly bound checkout
- **THEN** text is shown only when existing digest and confinement checks succeed, and no protected config is read as fallback
