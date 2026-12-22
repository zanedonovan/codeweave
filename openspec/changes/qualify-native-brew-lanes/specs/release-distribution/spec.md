## ADDED Requirements

### Requirement: Scoped native QA is not release acceptance
The candidate workflow SHALL permit bounded read-only native-binary and Homebrew HEAD checks without repeating the unrelated matrix. A release decision SHALL still require both complete native matrices on the exact candidate and all independent release predicates.

#### Scenario: An Intel dependency builds from source
- **WHEN** an ordinary native Intel Homebrew HEAD install builds an unbottled dependency
- **THEN** the dependency SHALL be resolved normally under an explicit finite time limit; a timeout, cancelled job or skipped dependency MUST NOT be described as a successful Codeweave install or test.

#### Scenario: Only one matrix is requested
- **WHEN** a scoped QA branch runs just the binary or HEAD formula checks
- **THEN** the other matrix SHALL remain unqualified; no scoped branch SHALL stage a release or publish a formula.
