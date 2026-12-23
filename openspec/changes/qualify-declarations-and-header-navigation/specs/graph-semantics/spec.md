## ADDED Requirements
### Requirement: Explicit C++ free-function declaration navigation
The analyzer SHALL distinguish a plain C header from a translation-unit C++ declaration requiring a qualified type, and SHALL NOT synthesize a call from a global name alone.
#### Scenario: Explicit binding
- **WHEN** a caller and a single definition include the same adjacent header with the same supported declaration, compatible literal arguments and no conflicting identity
- **THEN** the index can identify the source-declared target at the original call position.
#### Scenario: No shared declaration
- **WHEN** no shared declaration is visible, the target conflicts, or either endpoint is compiler-covered
- **THEN** this heuristic adds no call.
### Requirement: Native extraction and indexing evidence
The verifier SHALL distinguish source extraction and persisted indexing and report unsupported operations as such.
#### Scenario: Paired original assertions
- **WHEN** an original assertion needs selective indexing or a language-specific node
- **THEN** it observes the corresponding native operation or an explicitly recorded failure, never an inferred success.
### Requirement: Package-local Scala trait navigation
The graph SHALL distinguish an explicit type use from runtime dispatch.
#### Scenario: An unqualified generic type names a local trait
- **WHEN** a single package-local trait and same-directory source-backed unshadowed type use are present
- **THEN** retain extends or references at the original position, not calls.
#### Scenario: Ambiguous binding
- **WHEN** imports, shadows, multiple targets or compiler ownership prevent this proof
- **THEN** this source rule adds nothing.
