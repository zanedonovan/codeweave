## ADDED Requirements

### Requirement: Source-qualified CFML component factory navigation

A possible receiver method relation for a local bound by a direct literal component factory SHALL rely on exact source and admitted component identity, never an inferred external mapping or arbitrary matching method name.

#### Scenario: Literal direct component factory in an ordinary component
- **WHEN** a complete supported bare-script component has a certified ordinary local initialized by a direct intrinsic component factory and immediately returned through a bounded ordinary receiver member call
- **AND** the factory path names an unambiguous admitted component with a compatible visible declared member and compiler authority does not supersede the evidence
- **THEN** the graph MAY identify the source-qualified member candidate at the actual call location, with unverified runtime execution.

#### Scenario: Ambiguous authority or dynamic factory
- **WHEN** the apparent factory is shadowed, scoped indirectly, uses computed or unsupported arguments, lacks qualified source spelling, has unknown component authority or uncertain syntax, or the target path, member or visibility is ambiguous
- **THEN** the graph SHALL abstain from that factory-derived relation.

#### Scenario: Source change and compatibility
- **WHEN** the factory site, authority or target is removed, invalidated or restored
- **THEN** supported warm indexing and fresh indexing SHALL agree; existing constructor, typed argument, inheritance and raw declaration behavior SHALL be preserved. The unchanged original case denominator and any unsupported raw cases shall remain explicit.
