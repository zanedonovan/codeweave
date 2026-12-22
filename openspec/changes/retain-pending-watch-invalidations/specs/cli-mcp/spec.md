## ADDED Requirements
### Requirement: Retain observed invalidations until publication
The local supervisor SHALL maintain bounded invalidation state and SHALL NOT treat an empty queue, or a busy or failed sync, as proof that the checkout matches the published graph.
#### Scenario: Another edit arrives during publication
- **WHEN** a checkout edit arrives after the batch begins, even for the same path
- **THEN** a successful earlier batch leaves the new edit pending for a subsequent complete sync.
#### Scenario: Recoverable failure
- **WHEN** a sync encounters a temporary busy or ordinary failure
- **THEN** it retains observations and retries with bounded backoff; a busy attempt is not reported as a successful publication or a user-code error.
#### Scenario: Unbounded or untrusted notification
- **WHEN** valid checkout invalidations exceed the bounded ledger or the OS reports an event gap
- **THEN** scheduling preserves a full-rescan requirement without retaining unbounded filenames or following another checkout or archive.
