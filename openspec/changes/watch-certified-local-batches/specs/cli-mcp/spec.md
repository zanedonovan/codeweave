## ADDED Requirements

### Requirement: Scope local watcher publications conservatively
The watcher SHALL form a batch from one generation fence; it MUST NOT label full reconciliation as selective or infer freshness from no pending names. After prolonged failure it SHALL preserve the full recovery signal and bound retry frequency.

#### Scenario: Single plain source file
- **WHEN** a local event identifies a supported regular source file under the held checkout
- **THEN** the standard revision-bound selective indexer may publish that scoped edit only if it can prove its inputs.

#### Scenario: Unknown path or unusable proof
- **WHEN** a directory, deleted path, lost event, scope input, unsupported proof or periodic deadline requires reconciliation
- **THEN** attempt the full authorized checkout, retaining a recovery signal and the prior published revision on failure.

#### Scenario: Final checkout-provenance write fails
- **WHEN** a full watcher scan has new facts ready but its SQLite transaction cannot persist the matching checkout origin
- **THEN** the complete previously indexed generation, including file hashes, symbols, and origin, SHALL remain visible to new readers; an already pinned reader SHALL keep its old snapshot even after a later successful retry.
