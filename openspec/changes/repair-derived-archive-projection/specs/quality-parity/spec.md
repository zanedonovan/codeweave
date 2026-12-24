## ADDED Requirements

### Requirement: Derived repair qualification preserves exact observed and reference-only outcomes
Derived repair qualification SHALL distinguish actual historical unchanged-sync damage, native reconstruction and rollback, and legacy original reference-only tests. A user archive SHALL NOT be changed during development or verification.

#### Scenario: The exact prior .73 fixture contains attributable projected damage
- **WHEN** the synthetic source/SQLite fixture with five real call sites and 33,000 target orphan reference rows is executed on the pinned prior CLI
- **THEN** observed original native behavior and any no-change projection defect MUST be recorded on the exact artifact before implementing a fix. If not reproduced, reconsider the proposed change; do not claim a baseline result without execution.

#### Scenario: Current repair is evaluated
- **WHEN** the exact current candidate repairs the temporary fixture or receives negative controls
- **THEN** verification MUST check real old/fresh reader snapshots, sibling scope, accurate same revision, distinct sites, exact newly rederived ordinary proof equality and actual independent normal full fresh index equality, warm no-op, no source bytes retained, actual same-revision race, genuine FK-off cross-owner/ambiguous peer refusal and exact peer graph/FTS/provenance retention, same-size edit and rename of an already sampled file before the final identity/stamp fence, rejection before semantic read of counterfeit schema and target hint/manifest refusal with peer hint retained, and actual failed-transaction rollback/retry. Old-epoch archives are refused rather than silently upgraded. Named selected compiling faults MUST have genuine passing baseline and failing assertions, not infra failures.

#### Scenario: Original Node cleanup/performance bodies execute
- **WHEN** the exact pinned `orphaned-refs-sweep` #118/#144/#158/#190, `batched-ref-cleanup` #84/#103/#118, `db-perf` #125/#148/#333 bodies run unchanged
- **THEN** their 10 actual original results and 33 static expectation sites SHALL remain reference-only for this capability. Their Node intermediate row-state, row-ID cleanup or named version/index constraints SHALL NOT be modeled by fabricated native responses or counted as new raw pairs. Native real source/SQLite controls remain independently bound evidence.
