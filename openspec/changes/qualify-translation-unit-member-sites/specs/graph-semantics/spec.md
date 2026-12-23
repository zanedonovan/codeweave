## ADDED Requirements
### Requirement: Scope ordinary inline C++ member references to the translation unit
The index MUST NOT select another translation unit's inline declaration by matching a name.
#### Scenario: Explicit accessible declaration before call
- **WHEN** a simple niladic free function calls a uniquely matched public inline member on a directly declared local object or via an explicitly qualified static type
- **THEN** the outgoing and incoming calls may navigate to that exact same-file member, with per-translation-unit source evidence only.
#### Scenario: Refusal and revision
- **WHEN** the class or method becomes private, overloaded, compiler-owned or preprocessor-dependent
- **THEN** the local fallback must not retain its previous edge or substitute a namesake from a different file.
