## ADDED Requirements
### Requirement: Explicit confined embedded-project opt-in
The local operator SHALL be able to inspect one selected checkout's embedded opt-ins and preview or explicitly apply exact directory additions. The command MUST NOT scan source, mutate an archive, edit other keys, or treat malformed input as authorization.
#### Scenario: Explicit opt-in
- **WHEN** a caller previews then applies a new directory in an otherwise valid project configuration
- **THEN** preview writes nothing, apply atomically merges a single addition and replay adds nothing.
#### Scenario: Changed or unsafe metadata
- **WHEN** the fixed configuration is ambiguous, not a regular single-link file, outside the held checkout, or replaced during a cooperative write
- **THEN** the operation fails without overwriting the selected or redirected configuration.
#### Scenario: Durable scope and safe reindex
- **WHEN** an operator reindexes a changed checkout using a valid archive
- **THEN** the resulting graph reflects selected files and retains no removed symbols in the new revision; a pinned reader retains its former revision and invalid or unknown archives are not replaced.
#### Scenario: Quiet successful publication and failed final provenance
- **WHEN** a caller explicitly requests quiet full re-index
- **THEN** a successful publication suppresses stdout, not errors; if recording the proposed revision's provenance fails, the old archive and its graph remain intact for existing and new readers.
#### Scenario: An immutable Git export cannot be partially published
- **WHEN** recording the explicit commit identity for a Git object export fails
- **THEN** its graph does not replace the previous revision; a successful retry records immutable provenance but never authorizes checkout read-through.
