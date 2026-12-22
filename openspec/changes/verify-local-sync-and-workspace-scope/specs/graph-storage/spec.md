## ADDED Requirements
### Requirement: Nonmutating local source comparison
The indexer MUST compare admitted working-tree bytes with one selected published repository revision and MUST separate added, modified and removed source paths from extraction misses.
#### Scenario: An untracked file is already indexed
- **WHEN** an unchanged untracked file is previewed a second time
- **THEN** it SHALL NOT be pending, and a later same-length byte change SHALL be reported without changing the saved revision.
#### Scenario: Sync publishes after content changes
- **WHEN** a successful sync publishes a new revision
- **THEN** its change counts SHALL describe the admitted sources relative to its actual previous revision, including deleted paths.
