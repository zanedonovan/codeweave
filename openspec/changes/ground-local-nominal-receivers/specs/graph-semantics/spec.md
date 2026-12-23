## ADDED Requirements
### Requirement: Proven local nominal receiver binding
The index MUST NOT choose an implementation solely from a bare method name.
#### Scenario: Explicit local class or struct
- **WHEN** an ordinary local Python class is instantiated, or a Rust local struct literal or an explicitly typed borrow selects a uniquely compatible inherent member
- **THEN** the supported call navigates to its source declaration and same-named unrelated members remain absent; Python exposes only declared potential dispatch.
#### Scenario: Visibility, ambiguity and change
- **WHEN** the C# member is private to another class, a receiver is rebound, or the document is compiler-owned
- **THEN** a native guess must not invent a target; a supported corrected public C# member can be navigated from its actual local construction site.
### Requirement: Fixed cohort reporting
Measurement MUST keep all 32 previously attempted upstream invocations separate from author-created controls.
#### Scenario: Invalid compiler source
- **WHEN** the literal C# source is rejected with CS0122 and an independently corrected public variant compiles
- **THEN** the two outcomes remain separate, with exact source and public graph evidence.
