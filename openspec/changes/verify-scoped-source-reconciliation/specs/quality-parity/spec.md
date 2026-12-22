## ADDED Requirements
### Requirement: Literal and corrected sync cases remain distinct
A compatibility report MUST keep unchanged upstream test outcomes separate from source-corrected positive controls.
#### Scenario: Undeclared global in an ES module
- **WHEN** an original setup expects a bare name to bind to an unrelated module's export
- **THEN** its setup failure remains visible and the real import, re-export, delete and restore controls are measured separately.
