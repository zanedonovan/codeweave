## ADDED Requirements

### Requirement: Repository-scoped local derived repair requires explicit authorization
`repair-derived` SHALL be available only as an explicit local Unix CLI operation with required command-line `--db`, `--repo`, checkout, `--at-revision`, and `--yes`. It SHALL use the existing protected-root and identity-bound existing-writer path, not implicit setup, repair by reader, remote transport or daemon control.

#### Scenario: A local owner requests a repair with complete selection
- **WHEN** the existing exact archive, published revision, canonical held checkout binding and native writer lease are valid
- **THEN** the command SHALL validate canonical schema before any semantic archive read and reverify these authorities around acquisition and before actual atomic repair, report the same source revision and actual reconstructed/publication result, and omit source, private binding digest/path, arbitrary diagnostics and unmeasured freshness claims.

#### Scenario: Selection, permission or lock is absent or conflict observed
- **WHEN** explicit flags are missing, archive or checkout identity is wrong, a writer lease is held, the archived profile is unsupported or input is ambiguous
- **THEN** the command SHALL refuse, SHALL NOT create/setup/clear a database or switch repository/root, and SHALL NOT mutate user configuration/hooks or install any background repair. Ordinary lock/SQLite sidecar behavior does not imply a graph write.

#### Scenario: Reader, watcher or agent uses existing graph tools
- **WHEN** an ordinary read, sync, daemon, watcher, HTTP/MCP or SDK remote operation occurs
- **THEN** it SHALL NOT automatically invoke this repair or gain additional authority. Existing ordinary source and transport semantics remain unchanged.
