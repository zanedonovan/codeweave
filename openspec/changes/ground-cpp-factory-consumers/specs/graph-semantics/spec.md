## ADDED Requirements
### Requirement: C++ explicitly declared factory consumer
The native graph MUST identify a supported C++ factory caller's declared receiver from the visible header and an exact matching method definition rather than choosing a same-name global method.
#### Scenario: Explicit return type chains
- **WHEN** a caller directly includes a local header with unique visible factory, concrete result class and public method and the matching method definition includes that same class declaration
- **THEN** the caller resolves to that matching method, including supported locally bound auto or explicit receivers.
#### Scenario: Insufficient evidence
- **WHEN** the factory is overloaded, pointer access mismatches, the receiver is shadowed, a participating file is compiler-owned, or origin and definition do not share the header identity
- **THEN** the inferred call is withheld rather than selecting a same-name decoy.
