## ADDED Requirements

### Requirement: Run original edge uniqueness assertions without changing evidence semantics
The verifier SHALL replay the complete six-case db-perf edge identity uniqueness group using actual SQLite counts and Index metadata in both engines, with no fixture-value dedup in the adapter.

#### Scenario: Historical storage-convention differences
- **WHEN** upstream requires a particular SQLite index name or coalesces evidence with different metadata
- **THEN** the native outcome is reported without synthesizing that index or deleting distinct evidence to pass.
