## ADDED Requirements

### Requirement: C++ scalar callback-array subscript navigation

The ordinary source-only same-translation-unit callback-array bridge SHALL recognize exactly one scalar C++ subscript argument, preserving the existing typed-table and selector authority, exact source coordinates and original C behavior. The bridge MUST NOT claim runtime selection or broaden unsupported registration forms.

#### Scenario: Explicit single scalar selector

- **WHEN** an admissible C++ callback array with exact existing typed source registration is directly invoked with a single strict decimal literal, identifier or call-expression selector
- **THEN** the graph SHALL publish the same bounded possible source-supported handler relationships as the ordinary C profile, using original raw locations and established provenance.

#### Scenario: Unsupported or ambiguous subscript

- **WHEN** the subscript has multiple arguments, comma or initializer expressions, unsupported numeric spelling, shadowed or mutated arrays, or other existing incomplete authority
- **THEN** the affected inferred links SHALL be absent and unaffected qualified siblings remain; warm, fresh, restored and no-op results remain consistent.
