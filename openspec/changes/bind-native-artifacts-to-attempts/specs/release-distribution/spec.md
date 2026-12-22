## ADDED Requirements
### Requirement: Reject cross-attempt native archive substitution
Candidate verification SHALL consume only the four exact target archives created in the current workflow run and attempt. Any extra, missing or misplaced archive/sidecar SHALL block merging. Strict consumers SHALL download the matching verified set.
#### Scenario: Partial retry
- **WHEN** a rerun has three new artifacts and only an earlier attempt's fourth artifact
- **THEN** verification fails and no strict candidate or release is produced.
