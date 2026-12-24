## ADDED Requirements

### Requirement: Bounded authorized project rank inputs
The scanner SHALL derive ranking hints only from admitted fixed-root regular `go.mod` and `package.json` leaves, using bounded held directory and identity-checked no-follow reads after existing corpus policy. Unproven or malformed leaves SHALL contribute no hint.

#### Scenario: Canonical declarations are admitted
- **WHEN** an authorized root manifest contains one complete supported declaration
- **THEN** indexing derives a bounded normalized token without retaining unrelated source or values

#### Scenario: Ambiguous and unauthorized inputs abstain
- **WHEN** a manifest is excluded, linked, oversized, malformed, ambiguously decoded, or changes during held read and publication checks
- **THEN** no hint is certified from that input and no raw private bytes are exposed

### Requirement: Absent-manifest selective publication
Selective indexing SHALL be allowed for hints only with verified absence of both fixed leaves in prior and proposed revisions and unchanged admission policy. Manifest presence or policy uncertainty SHALL require full reconciliation.

#### Scenario: Manifest revision changes
- **WHEN** a manifest appears, is removed, renamed, excluded or changes while selecting a partial update
- **THEN** full reconciliation updates or revokes the hint; rejected operations preserve the old pinned revision
