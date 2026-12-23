## ADDED Requirements
### Requirement: Local CLI identity and read-only startup
The CLI SHALL report its own shipped identity for all documented standalone version spellings. Read commands SHALL expose local archive/repository selection and their redirected JSON SHALL remain uncolored. The stdio server SHALL NOT infer project authority from a client root or initialize a watcher.
#### Scenario: An operator probes version without a database
- **WHEN** the sole argument is version, -v, -version, --version, or -V
- **THEN** the CLI prints the same native release identity and does not create an archive.
#### Scenario: A reader selects a published repository
- **WHEN** an operator selects a repo inside an explicit archive and requests no-color on a read command
- **THEN** redirected output remains parseable without ANSI even when the environment asks for colors, and missing selections do not initialize an index.
#### Scenario: A client supplies filesystem hints during startup
- **WHEN** a stdio client supplies roots capability, rootUri or workspace folders with no configured repository
- **THEN** the handshake stays read-only and cannot grant source access or cause discovery or watcher setup.
