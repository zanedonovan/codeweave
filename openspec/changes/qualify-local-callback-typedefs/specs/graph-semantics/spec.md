## ADDED Requirements

### Requirement: Exact local callback pointer typedef qualification

The graph MUST support the existing bounded C/C++ source-value resolver for an ordinary explicit local function-pointer typedef immediately before a supported callback array or the callback field of a complete positional registration table, using the exact same signature and shared-header authority.

#### Scenario: Explicit alias and qualified source values
- **WHEN** exactly one admitted local ordinary pointer typedef binds the selected array element or table field, each initializer has a unique exact raw function reference, and its prototype and definition qualify through the same actual shared header
- **THEN** the graph MUST publish only the existing function-as-value reference, preserving its natural source coordinates and raw key and runtime verification false, and MUST preserve fresh/warm/no-op/restoration and disabled-value authority.

#### Scenario: Unproven alias or competing authority
- **WHEN** type spelling, declaration scope, pointer shape, signature, initializer, uniqueness, header visibility or compiler authority is unproved, or an alias chain, macro, incompatible qualifier or competing name occurs
- **THEN** the graph MUST abstain rather than infer runtime pointer flow or synthesize an ordinary call, preserving the natural raw reference.
