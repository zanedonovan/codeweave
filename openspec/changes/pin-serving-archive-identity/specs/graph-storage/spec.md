## ADDED Requirements
### Requirement: Pin supervised ownership
A daemon SHALL use only the authorized archive and lease from startup for local writes and authenticated reads, and SHALL NOT follow a published path to another database with its existing bearer token.
#### Scenario: Operator restores a different archive
- **WHEN** a running daemon observes the archive or its writer lock removed, renamed, aliased or rebound
- **THEN** it refuses access to the substituted archive and further publication requires an explicit restart; a pinned reader cannot acquire a replacement through that token.
#### Scenario: Ordinary revision update
- **WHEN** the archive and lease identities stay the same as the revision changes
- **THEN** new reads may see the new committed revision and concurrent existing read transactions stay pinned.
### Requirement: Explicit validated read-only reopen
A local embedded reader MAY explicitly switch a held connection to a different validated archive at its configured path on Unix. This action MUST neither create an archive nor admit a different application's database or a symlink.
#### Scenario: Path disappearance or invalid replacement
- **WHEN** no replacement exists or the new file fails validation
- **THEN** no replacement connection is adopted, no data is written and the previous read handle remains owned.
#### Scenario: Confirmed archive change
- **WHEN** a caller explicitly requests refresh after a different valid regular archive has arrived
- **THEN** the same reader can observe the replacement, and an immediate repeat reports no new change.
