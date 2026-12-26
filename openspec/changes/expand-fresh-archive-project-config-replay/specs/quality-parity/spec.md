## ADDED Requirements

### Requirement: Replay project-config with fresh original launcher provenance

Full local parity verification SHALL replay the 20 pinned project-config and index-command invocations on the same extracted candidate member, using an actual fresh original build whose source, dependency, complete distribution and execution receipt are bound to that workflow attempt.

#### Scenario: Proven reference build and invocation
- **WHEN** the current pinned source was built once from absent distribution output, the complete reviewed dist and launcher remain unchanged, and the original/native invocation meets the existing source and runtime custody rules
- **THEN** the census SHALL preserve exact raw results and may record qualified paired declarations, without claiming release readiness.

#### Scenario: Unproven build, cache or execution
- **WHEN** dist is stale, incomplete, substituted, symlinked unexpectedly, its receipt does not match the candidate attempt, the original cache mechanism is not exercised, or an invocation did not reach a source assertion
- **THEN** the affected result SHALL receive no paired credit, preserve the diagnostic, and never reduce the declaration denominator.
