## ADDED Requirements

### Requirement: Exact held file selection across ordinary definition queries

Ordinary Node, callers, callees and impact definition resolution MUST prioritize an explicitly named exact indexed file from the selected repository's held read snapshot, including qualified definition fallback, without broadening source authorization or changing the ordinary response schema.

#### Scenario: An exact indexed file is selected

- **WHEN** a caller supplies a file hint that matches an exact held path under the existing selector normalization
- **THEN** return only definitions in that path, including an explicit miss when the symbol, ID, qualified spelling or line has no definition there. A nested suffix must never supply a substitute.

#### Scenario: No exact held file exists

- **WHEN** the selected repository does not hold the exact hinted path
- **THEN** preserve existing bounded suffix resolution and genuine ambiguity, without treating another repository's exact file as authority or performing a wider fallback.

#### Scenario: Snapshot publication changes path availability

- **WHEN** a newer published revision adds or removes an exact indexed file while an existing read view remains pinned
- **THEN** the pinned view retains its prior exact/suffix file decision, while a later view resolves against the new held inventory. Preserve file-only Node, unhinted definition identities and source-retention policy.
