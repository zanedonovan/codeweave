## ADDED Requirements

### Requirement: Adaptive verified checkout Explore

The verified local Explore path SHALL adapt already-authorized digest-matched bodies using the existing planner and budget. It MUST NOT sample additional files, reintroduce archived or elided bodies, or grant source access. Dynamic hints MUST observe the final displayed projection.

#### Scenario: Matched source and adaptive rendering
- **WHEN** a caller uses the existing verified checkout grant and the adaptive planner selects a supported flow
- **THEN** preserve selected flow bodies, elide eligible siblings and display their indexed signatures within existing source and response limits.

#### Scenario: Disabled adaptation or unsafe source
- **WHEN** adaptation is disabled, matched evidence is absent or stale, or verified source scope is invalid
- **THEN** use the existing safe disposition and ordinary presentation without claiming matching local source or a new runtime call path.
