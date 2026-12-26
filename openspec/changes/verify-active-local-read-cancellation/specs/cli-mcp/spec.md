## ADDED Requirements

### Requirement: Active local indexed read cancellation verification

The existing local indexed read contract SHALL withhold a completed-but-unpublished response when the caller cancels an already admitted read, and SHALL retain the active permit until the blocking worker exits, preserving the published archive and subsequent successful indexed queries.

#### Scenario: Completed query blocked before response

- **WHEN** a real indexed query has computed its result but the worker still owns the active permit and the parent cancels before response release
- **THEN** the handler SHALL return the exact cancellation error before worker release, without a successful response payload or early permit reuse, and after the worker drains a subsequent same-revision query SHALL return the exact result with unchanged archive bytes.
