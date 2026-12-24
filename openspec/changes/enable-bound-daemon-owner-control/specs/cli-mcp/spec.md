## ADDED Requirements

### Requirement: Explicit generation-bound local daemon owner control
A supervised daemon MAY enable local owner control only through an explicitly named existing private directory. Read-only status SHALL have no authority to open/create the graph or mutate control records. A stop request MUST be explicit, select an observed current generation, and be confined to that generation's local authority. Read-only graph clients and bearer tokens SHALL NOT authorize stop.

#### Scenario: An explicitly selected daemon becomes ready
- **WHEN** a configured owner-control directory, exclusive current-generation and supervisor locks, bound endpoint, OS watcher and reader pool are verified
- **THEN** the daemon SHALL publish one small matching ready ticket and named local status can report that verified run, independently of any one-shot graph writer.

#### Scenario: Startup fails or a stale record survives a crash
- **WHEN** endpoint binding fails, a prior generation ended, or a stale intent remains across a later restart
- **THEN** no unready generation may be reported as ready, failed binding cannot open/create the writer or publish a control record, and a previous nonce SHALL NOT stop a later run.

#### Scenario: The exact owner requests graceful stop
- **WHEN** a local owner explicitly requests the currently verified generation
- **THEN** the daemon SHALL consume only its matching private intent, acknowledge drain, preserve atomic in-flight graph publication/rollback and hold the lifecycle locks until actual runtime and blocking workers finish. A finite wait must distinguish an unconfirmed request from observed inactivity.

#### Scenario: The selected local control authority is compromised
- **WHEN** a directory, named lock, ticket or request is linked, replaced, malformed or no longer matches the held owner evidence
- **THEN** no request may redirect control to another daemon, PID, archive or external file; the opt-in supervisor may safely terminate itself on lost authority rather than pretend the control channel remains live.
