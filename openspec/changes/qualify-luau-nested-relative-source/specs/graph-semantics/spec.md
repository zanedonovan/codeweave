## ADDED Requirements

### Requirement: Bounded standalone Luau nested relative module source navigation

The graph MUST extend its standalone Luau relative source target proof to a canonical bounded slash-separated path when every component is supported and the exact target is admitted.

#### Scenario: Explicit nested relative target with unrelated decoy
- **WHEN** a supported direct require literal names a descendant such as ./Util/helper, each component is exact and uniquely held, no competitors or project markers exist, and the admitted target has matching source identity
- **THEN** the graph MUST publish only the existing possible source target relation at the natural raw import coordinate to that target, without assigning runtime verification or changing raw reference resolution.

#### Scenario: Competitor or lost path authority
- **WHEN** any intermediate scope has a competing same-stem file or case-insensitive spelling, an unsafe path, an omitted competing path or project marker, changed held identity, or an endpoint without admission or covered by SCIP
- **THEN** the graph MUST abstain and retract stale links; a restoration MUST agree with fresh indexing and no-op publication.
