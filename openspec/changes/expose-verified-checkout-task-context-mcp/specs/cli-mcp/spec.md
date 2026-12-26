## ADDED Requirements

### Requirement: Independently grant local verified checkout task context
The operator SHALL explicitly grant the dedicated Unix stdio checkout-context tool with a selected local archive, published repository and physical checkout root. The tool SHALL accept only the existing task-context arguments and exact current revision. The CLI checkout-source option SHALL NOT become a request option; ordinary and remote tools SHALL NOT inherit this grant.

#### Scenario: The exact selected published checkout matches
- **WHEN** a caller uses the independently granted tool at the exact revision with matching indexed source
- **THEN** return bounded ranked context with verified checkout bodies, preserving indexed evidence and the existing result budget, without persisting source.

#### Scenario: Missing, changed or invalid authority
- **WHEN** the grant is absent, a caller supplies a path or foreign repo, the revision is stale, or archive or physical root identity is invalid
- **THEN** refuse without partial source output.

#### Scenario: The selected source is unavailable
- **WHEN** a selected body is drifted, absent, protected, oversized or exceeds the attempt limit
- **THEN** withhold that body without retained fallback.
- **WHEN** cancellation is observed
- **THEN** refuse output and release the worker only after the actual blocking work drains.
