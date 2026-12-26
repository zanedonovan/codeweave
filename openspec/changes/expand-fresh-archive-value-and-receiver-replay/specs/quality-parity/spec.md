## ADDED Requirements

### Requirement: Replay value and receiver original bodies on the same release candidate

Full local parity verification SHALL replay the pinned function/value-reference and receiver cohorts against the exact current extracted member and original upstream bodies, retaining actual invocation outcomes and their source-bound declaration or parameter identity.

#### Scenario: Complete distinct paired source evidence
- **WHEN** an exact current cohort runs both bodies with validated assertions and the complete pinned static or parameterized source manifest
- **THEN** the census SHALL record each distinct measured declaration once, preserve raw differences, and leave the full release gate closed.

#### Scenario: Unproven or incomplete invocation
- **WHEN** a result is stale, substituted, skipped, unasserted, extraction-refused, otherwise preassertion-failed, duplicated, overlaps an existing declaration, or omits any parameter row
- **THEN** it SHALL not receive new paired evidence credit, and diagnostics SHALL preserve the reason without decreasing the declaration denominator.
