## ADDED Requirements

### Requirement: Observe local storage behavior after a real writer crash
The verifier SHALL run all three DatabaseConnection WAL helpers, one checkpointWalTruncate, and five WAL heal after killed sessions tests from the pinned upstream corpus unchanged against the reference and real native store.

#### Scenario: Crash recovery and storage identity
- **WHEN** the two kill fixtures grow and leave a real WAL behind
- **THEN** evidence records each unchanged outcome and hashes of the test bytes, native code observer and runner; process crashes, early returns and unavailable operations do not count as passing assertions.
