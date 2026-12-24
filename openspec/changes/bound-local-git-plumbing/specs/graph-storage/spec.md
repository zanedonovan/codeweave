## ADDED Requirements
### Requirement: Failed commit materialization preserves publication
On supported Unix targets, an incomplete immutable Git commit materialization MUST NOT replace a published graph or advertise a new revision.
#### Scenario: Deadline before complete materialization
- **WHEN** an index-commit request times out while obtaining Git objects
- **THEN** the existing published repository revision and pinned readers remain unchanged.
