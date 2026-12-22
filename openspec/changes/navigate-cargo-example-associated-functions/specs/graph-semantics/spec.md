## ADDED Requirements
### Requirement: Source-bound navigation in Cargo examples
A local index MUST qualify an ordinary associated-function call by the declared Cargo target, accessible nominal type and a matching visible inherent declaration. It MUST NOT select an unrelated trait implementation or infer active feature gates.
#### Scenario: Real re-exported associated function
- **WHEN** a recognized example imports an exported library type and calls its unique visible ordinary associated function with the declared parameter count
- **THEN** the public call graph includes the source-anchored call while an unrelated bare drop expression does not link to a different type's Drop implementation
#### Scenario: Target or declaration is unsupported
- **WHEN** an example is disabled, requires unproven features, or a call crosses an inaccessible, ambiguous or compiler-owned binding
- **THEN** the resolver withholds the inferred call rather than searching by name
#### Scenario: Snapshot recomputation
- **WHEN** a manifest-only edit disables an indexed example
- **THEN** sync retracts the associated relationship and agrees with a fresh index
