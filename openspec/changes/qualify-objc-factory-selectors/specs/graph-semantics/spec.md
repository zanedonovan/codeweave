## ADDED Requirements
### Requirement: Navigate a statically typed nested Objective-C selector without claiming runtime delivery
The indexer SHALL preserve static selector identity, receiver class, and provenance separately from whether an implementation executes.
#### Scenario: Explicit return type, inherited method or instancetype
- **WHEN** a scoped nested zero-argument class factory message has one consistently declared result class, the instance selector has one visible declaration and body there or on a proven superclass, and its input is not compiler-owned
- **THEN** the graph SHALL expose static selector navigation with the factory, result, destination and explicit non-runtime semantics.
#### Scenario: Nil or unsupported source
- **WHEN** the indexed factory body returns literal nil, the binding is ambiguous, the receiver is shadowed, or the requested selector is absent from the returned type
- **THEN** a proved static selector MAY be navigable despite nil but MUST NOT be described as an executed implementation; without a complete static proof no call to a same-named decoy SHALL be published.
