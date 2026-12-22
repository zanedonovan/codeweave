## ADDED Requirements
### Requirement: Reconciled declared Java dispatch
A compatible source-declared interface method and direct concrete implementation MAY be linked as possible virtual dispatch. Public graph navigation MUST distinguish that relation from an ordinary call site. Full sync MUST retract a dropped implements clause and regenerate its evidence when a declaration moves.
#### Scenario: An implementation is added or removed
- **WHEN** a class is added to or removed from the explicitly declared interface's implementation set
- **THEN** the resulting stable graph has the same navigation candidates as a fresh index of the same files, without an assertion of execution.
#### Scenario: Unproven matching names
- **WHEN** a same-named method has incompatible or ambiguous declaration evidence, belongs to an unrelated project, or either end is covered by compiler output
- **THEN** the source bridge does not add a candidate.
