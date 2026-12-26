## ADDED Requirements

### Requirement: Separate Linux reference QA archive custody

An explicitly selected Linux reference QA run SHALL use an exactly identified current x86_64 Linux packaged archive whose member matches the native producer and independently verified source-bound packaging.

#### Scenario: Exact single current QA artifact
- **WHEN** the archive, actual producer executable, candidate commit/tree, repository, workflow run/attempt, target, dedicated checksum and scope are all proven
- **THEN** the artifact MAY be used by a separately bound reference QA diagnostic, without conferring a complete release artifact set or stable approval.

#### Scenario: Invalid or conflated custody
- **WHEN** an archive or its identity is stale, substituted, incomplete, unverified, misrouted or used as if it were the full release set
- **THEN** the system SHALL reject the artifact or qualification and preserve the original four-target release requirements and full declaration denominator.
