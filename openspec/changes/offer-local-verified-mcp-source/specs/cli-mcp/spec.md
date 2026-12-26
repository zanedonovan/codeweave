## ADDED Requirements

### Requirement: Explicit fixed-checkout MCP source authority

Only an explicit operator-selected Unix stdio checkout-source profile SHALL display digest-matched node and Explore source from a fixed checkout and the same published primary repository read view.

#### Scenario: Selected displayable source matches the indexed digest

- **WHEN** the local operator enables the profile and a selected source body matches the held indexed digest
- **THEN** display bounded verified checkout source with indexed-digest coordinates and explicit origin in JSON and authorized Markdown. Preserve ranking, file-window semantics and existing budgets.

#### Scenario: Ineligible or changed source

- **WHEN** source is protected, unsafe, ambiguous, absent, drifted, oversized, unrequested or outside the selected source budget
- **THEN** do not display unchecked or fallback archived primary bodies. Do not read caller-supplied paths or persist source. Preserve existing source privacy.

### Requirement: Preserve ordinary archive and transport authority

- Default node/Explore, metadata-only freshness, task context, shared HTTP/connect, foreign repository authority and existing catalog SHALL remain unchanged.
- The explicit profile SHALL NOT create source-derived graph relations or checkout-derived diagnostics beyond the bounded verified dynamic syntax projection specified separately. Node and Explore SHALL reject projectPath before alias selection, including foreign repository requests.

#### Scenario: Repository or root does not match the operator grant

- **WHEN** node or Explore supplies projectPath, or the configured checkout is not the bound and still-visible root
- **THEN** refuse the operation. A foreign repo ID without projectPath remains archive-only.

#### Scenario: Operator grant is absent

- **WHEN** a caller uses an ordinary or shared transport
- **THEN** retain archive-only behavior and do not infer a grant from request arguments.
