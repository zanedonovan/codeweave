## ADDED Requirements
### Requirement: Preserve Terraform source-expression and adapter identity
Canonical Terraform extraction and publication SHALL distinguish a unique direct literal from text nested in an expression, and a known adapter from an unrelated similarly named module.
#### Scenario: Literal and expression differ
- **WHEN** an input contains both a local module with a unique plain quoted source and another module whose source is computed, interpolated or repeated
- **THEN** only the literal is usable for local file navigation, and a computed provider alias is not materialized as a concrete provider.
#### Scenario: Configured module owner is exact
- **WHEN** a module names the known CloudPosse remote-state adapter with a unique static component identity and output in the admitted source
- **THEN** a possible source-level reference may be exposed, without claiming that the current state or root inputs are known.
#### Scenario: Missing evidence and retraction
- **WHEN** the adapter is replaced by another provider or local path with the same basename, component names or outputs conflict, or a required literal disappears
- **THEN** do not guess an output; a warm update MUST retract stale derived links and agree with a newly indexed graph.
