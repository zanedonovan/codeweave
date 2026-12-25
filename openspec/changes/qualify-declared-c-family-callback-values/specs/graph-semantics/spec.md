## ADDED Requirements

### Requirement: Qualify declared C-family primitive initializer values

The indexer SHALL resolve an ordinary file-scope primitive function-pointer array initializer value only when a bounded exact typed slot, an existing raw function-value site, one shared admitted literal header and a unique compatible same-dialect definition are proved by the existing default include authority. This MUST NOT infer invocation or a global unqualified symbol match.

#### Scenario: Explicit compatible function value

- **WHEN** a supported literal initializer and exact declaration/definition evidence agree at the raw identifier site
- **THEN** the graph SHALL record one heuristic references edge with the exact existing callback identity and runtimeVerified false, preserving raw extraction facts and existing direct-call behavior.

#### Scenario: Refuse uncertain declarations and unsupported sites

- **WHEN** an input is omitted, inconsistent, repeated, ambiguous, over budget, unsupported, covered by SCIP or outside the default include or value-reference authority
- **THEN** the new callback value lane MUST abstain. No pointer-flow, overload, runtime or global-name inference is granted.

#### Scenario: Revise the declared value

- **WHEN** a literal initializer, header, definition or authority changes
- **THEN** full publication MUST retract stale source references, match a fresh index and preserve raw observations and normal graph behavior on unchanged input.
