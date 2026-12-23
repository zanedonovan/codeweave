## ADDED Requirements
### Requirement: Replay additional local cohorts on the same extracted archive member
Full local release verification SHALL execute the complete sync/workspace cohort on the exact artifact of the same candidate run and attempt. It SHALL not allow this additional bounded cohort to authorize stable release.
#### Scenario: An old or partially matching report
- **WHEN** a shard report is stale, incomplete, unasserted, substituted or has overlapping declaration identities
- **THEN** it receives no additional approval; the diagnostic identifies what was not measured.
