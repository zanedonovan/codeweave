## ADDED Requirements

### Requirement: Scoped coverage QA is not release acceptance
The candidate workflow SHALL provide a read-only coverage-only QA push route that reuses the same exact-revision workspace measurement, inventory checks and line/branch gate as strict manual validation. Other qualification jobs SHALL NOT run on this route. A failed or missing measurement MUST NOT qualify a release; measured incomplete results SHALL remain visible.

#### Scenario: Coverage-only QA is requested
- **WHEN** a maintainer pushes a reviewed revision to the explicit coverage QA branch
- **THEN** only the coverage measurement job runs and unrelated native, Homebrew, parity, mutation and draft jobs remain skipped.

#### Scenario: The report is incomplete
- **WHEN** the workspace measurement finds uncovered lines or branch outcomes, or no valid report is produced
- **THEN** the gate remains non-success and any measured counters remain available for review without claiming stable readiness.

#### Scenario: A strict tagged draft is requested
- **WHEN** an authorized manual run requests a draft for a matching version tag
- **THEN** the existing complete native, Homebrew, coverage, semantic, full-local-parity and mutation dependencies remain required in that run.
