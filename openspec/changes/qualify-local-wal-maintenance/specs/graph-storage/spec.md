## ADDED Requirements
### Requirement: Explicit connection-scoped WAL deferral
The local writer SHALL permit explicitly requested autocheckpoint deferral around the same atomic publication. It SHALL restore its prior setting on both success and failure. Any attempted postcommit maintenance SHALL use the same validated database handle, not edit SQLite's journal files, wait indefinitely or claim a guaranteed size limit despite pinned readers.
#### Scenario: Reader pins old revision during deferral
- **WHEN** a publication completes with a reader pinning the preceding revision
- **THEN** the writer restores its autocheckpoint setting, the reader observes only the original revision, and busy checkpoint results do not invalidate the committed new revision.
### Requirement: Exact built-in index repair
A local writer MAY create missing canonical structural indexes after exact schema/ownership validation and explicit operator request. It SHALL never drop incompatible objects, rewrite arbitrary schema, or automatically repair on read-only opens.
#### Scenario: Interrupted or damaged catalog
- **WHEN** a known index is missing and the expected table/index declarations are intact
- **THEN** the authorized repair creates the known index atomically without changing any graph rows; an incompatible declaration prevents all repair writes.
### Requirement: Operator-selected local debounce
The local watcher SHALL use a validated optional debounce environment setting within its documented interval bounds, subordinate to an explicit command-line interval.
#### Scenario: Conflicting configuration
- **WHEN** the environment has a valid integral interval but an explicit command chooses another
- **THEN** the explicit interval is effective and neither value modifies archive or project configuration.
#### Scenario: Explicit quiet window for a one-file batch
- **WHEN** a single named file changes and the operator selected a valid 2,000 ms debounce
- **THEN** the ordinary event-triggered publication waits that quiet interval rather than applying the implicit default's 300 ms small-batch shortcut. Periodic recovery and storage-error retry remain separate policies.
