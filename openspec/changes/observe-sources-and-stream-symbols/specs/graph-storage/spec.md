## ADDED Requirements
### Requirement: Explicit and bounded source observation
A local source reader SHALL identify the selected revision and byte origin separately from checkout status. It SHALL return only verified checkout bytes or retained indexed bytes after display-policy checks. It SHALL NOT publish changed bytes, follow symlinks, or use a remotely supplied checkout path.
#### Scenario: Modified without changing size
- **WHEN** a selected indexed regular file has different bytes of the same length
- **THEN** the observation reports drift and may return only the retained indexed body, or no text if retention was disabled.
#### Scenario: No live source entitlement
- **WHEN** no checkout is selected, the checkout is not the bound repository, the name is unsafe or the record is not indexed
- **THEN** no live source is read or claimed fresh.
### Requirement: Revision-pinned symbol scan
A read view SHALL stream bounded identities of one node kind from exactly one published repository. It SHALL allow independent by-ID queries during the scan without an additional connection or loading raw node payloads.
#### Scenario: Concurrent replacement while scanning
- **WHEN** another connection publishes a new revision during a scan
- **THEN** the current scan and its nested lookups continue to see the old revision, and the next read sees the new revision.
### Requirement: Honest local archive maintenance
Writer-only maintenance SHALL preserve all graph rows during optimization. A scoped removal SHALL NOT clear another repository. An absent read-only archive SHALL NOT be created.
#### Scenario: Maintenance and rollback
- **WHEN** a writer optimizes an existing archive and a later scoped deletion cannot commit
- **THEN** a fresh reader still observes the committed graph, as does a previously pinned reader.
