## ADDED Requirements

### Requirement: Explicit imported Java instance field navigation

The graph MUST support bounded declaration-level navigation for a direct ordinary Java instance field receiver with an explicit imported type and verified source binding, reusing the existing imported receiver target authority.

#### Scenario: Constructor-assigned field and unshadowed direct calls
- **WHEN** a single supported private final imported field and exact constructor assignment bind the field, and a flat zero-parameter method calls that field through this.field or a bare unshadowed identifier
- **THEN** the graph MUST link the natural call coordinate only to the uniquely admitted public target member with matching supported signature and possible virtual dispatch; runtime verification remains false.

#### Scenario: Ambiguous binding or compiler authority
- **WHEN** the field, constructor, receiver syntax, import, provider, signature, source ownership, or compiler overlay is ambiguous or outside the supported profile
- **THEN** the graph MUST abstain rather than infer runtime injection, and stale evidence must retract with warm/fresh/no-op equivalence.
