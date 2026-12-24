## ADDED Requirements

### Requirement: Snapshot-local project name ranking
Explore SHALL consult bounded private rank hints from the candidate's repository in the same held database snapshot, not from checkout files. Hint terms SHALL affect weak path ranking only and preserve exact symbol, file, bare and all-hint query precedence, scope and output contracts.

#### Scenario: No-retain ranking and sibling isolation
- **WHEN** two declarations have equal independent evidence and a misleading project-name path competes with a corroborating ordinary path
- **THEN** the actual CLI and rmcp rank by the candidate repository's certified hints even with no source retention, without affecting sibling hints or exact queries

#### Scenario: Input content does not leak
- **WHEN** unrelated private manifest fields are present or rejected inputs are checked
- **THEN** raw content is absent from logical retained source where disabled, public results and error/log outputs; no physical SQLite page erasure is claimed
