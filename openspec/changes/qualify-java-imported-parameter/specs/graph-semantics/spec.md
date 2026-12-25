## ADDED Requirements
### Requirement: Source-qualified Java imported parameter calls
A source-level Java call MAY link to the unique public declared member of an explicitly imported ordinary source class through a direct statically typed method parameter when supported argument and return shapes agree. It MUST NOT claim execution or concrete runtime dispatch.

#### Scenario: Explicit unique parameter receiver
- **WHEN** an ordinary Java method invokes a supported member through its unshadowed direct parameter and the explicit import and target declaration are unique
- **THEN** publish a possible call at the existing raw coordinate, with heuristic provenance and runtimeVerified false.

#### Scenario: Existing default Lombok source model
- **WHEN** a supported field-backed accessor is already projected and survives the existing annotation/configuration scope guard
- **THEN** navigation may target that existing projection, retaining processorVerified false, without synthesizing another member.

#### Scenario: Ambiguity or unsupported authority
- **WHEN** import or declaration identity is ambiguous, receiver binding is reassigned or shadowed, a signature/visibility/return is unsupported, or source or target is compiler-owned
- **THEN** abstain without adding a namesake target; warm reindexing MUST retract unsupported relationships.
