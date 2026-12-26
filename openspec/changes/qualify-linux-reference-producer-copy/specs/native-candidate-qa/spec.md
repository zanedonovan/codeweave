## ADDED Requirements
### Requirement: Fast reference QA executable custody
The explicit Linux reference QA producer SHALL smoke-test and package one fresh single-link copy of the exact native build output. Consumer and release artifact policies remain unchanged.

#### Scenario: Cargo has a linked native output
- **WHEN** the current explicit Linux QA build produces a regular executable with an additional Cargo filesystem link
- **THEN** the workflow makes a fresh independent byte-identical copy before smoke tests and packaging
- **AND** the producer binds the archive member to that same strict single-link copy

#### Scenario: The build output is a symbolic link or the destination already exists
- **WHEN** the build output is a symbolic link or the dedicated copy directory already exists
- **THEN** the QA producer does not continue with a new or stale executable

#### Scenario: Ordinary release candidate
- **WHEN** the explicit Linux QA route is not selected
- **THEN** the ordinary native build, archive and four-target verification path remains in force
