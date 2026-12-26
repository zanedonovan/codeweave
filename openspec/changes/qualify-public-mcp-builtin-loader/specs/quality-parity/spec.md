## ADDED Requirements

### Requirement: Public MCP verification loads the actual Node SQLite builtin

The public MCP QA adapter MUST load the pinned runtime's explicit node:sqlite builtin through Node under Vitest, without a substitute package, mock or fallback.

#### Scenario: Native Vitest suite imports the adapter

- **WHEN** the pinned Vitest loader imports the local adapter
- **THEN** the bootstrap must load actual Node SQLite; if it fails, retain the transport refusal with no original-body credit. Existing original matcher, raw frame, source, revision and ownership qualification MUST remain.
