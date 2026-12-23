## ADDED Requirements
### Requirement: Qualified Drupal route navigation
The index MUST distinguish framework syntax candidates from uniquely grounded references between a routing file and a PHP declaration.
#### Scenario: Literal handler with matching source
- **WHEN** a module route specifies a literal defaults controller with an absolute class and method, the owning project and module are established, and the matching PHP file declares the unique concrete public method
- **THEN** the route can reference that method with source provenance, without implying deployed registration or a runtime call
#### Scenario: Indeterminate handler
- **WHEN** a scalar or unrelated mapping contains handler-like text, a class/method or scope is ambiguous, or the underlying source becomes ineligible
- **THEN** no corresponding qualified edge is published and a new index retracts stale results
