## ADDED Requirements
### Requirement: Explicit initialized repository
An explicitly initialized repository SHALL have a distinct unindexed revision with no graph facts or source authority. Ordinary setup SHALL NOT create arbitrary repositories; reads of unknown scope SHALL remain errors.
#### Scenario: Known empty scope
- **WHEN** a local writer initializes one previously absent named repository
- **THEN** its selected read view can return empty graph results, its indexed timestamp is absent and it has no checkout-root binding.
### Requirement: Compare-and-swap clear
A local clear SHALL require one existing named scope and its current revision. It SHALL remove only that repository's graph facts and replace its identity with a new unindexed marker in one SQLite transaction.
#### Scenario: Clear while a reader is pinned
- **WHEN** a writer clears the selected published revision and another connection already holds a read view
- **THEN** that reader sees the previous revision, new readers see only the initialized empty scope, and an unrelated repository is unchanged. A failed or stale clear leaves the old graph intact.
### Requirement: Truthful publication state
A repository's time and completeness SHALL refer to proven publication evidence. The absence of an indexed revision or an old/manual snapshot without scan accounting SHALL NOT imply a completed full scan.
#### Scenario: Process dies during an index
- **WHEN** a local writer fails before committing a newer graph
- **THEN** the preceding revision and any scan receipt remain valid, and no unsupported durable indexing marker is reported as current process liveness.
