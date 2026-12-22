## ADDED Requirements

### Requirement: Report effective SQLite storage settings
Local archive diagnostics SHALL report the actual driver, journal mode, and busy timeout of the open native connection rather than hardcoded defaults or an unrelated observer's settings.

#### Scenario: Independent reader during exclusive write transaction
- **WHEN** one WAL connection holds an exclusive writer transaction
- **THEN** another read-only connection can read the previously committed graph without waiting for commit.
