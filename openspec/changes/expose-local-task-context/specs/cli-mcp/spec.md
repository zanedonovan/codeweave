## ADDED Requirements

### Requirement: Explicit local MCP task context

An operator MAY enable the typed task-context MCP tool only for an explicitly selected local archive and repository. It SHALL accept the current exact published revision and existing text-query context options, enforce the existing bounds, and return the same repository-local graph projection from one cancellable read view. It MUST NOT accept caller-selected repository or checkout paths, read live source, or join the default or remote catalogs.

#### Scenario: Explicit read
- **WHEN** an authorized local MCP agent requests context at the selected published revision with valid options
- **THEN** the result equals the existing Store task-context JSON projection, including its bounded graph evidence and retained-source policy.

#### Scenario: Revoked source or stale publication
- **WHEN** the archive omits source, the selected revision has changed, or the requested archive repository is not published
- **THEN** unavailable source is not recovered from disk and stale or unindexed queries are refused.

#### Scenario: Separate authority and budget
- **WHEN** a caller supplies a different repository, path or invalid options, or requests the tool without its explicit local grant
- **THEN** the request is denied before context processing and no other catalog or remote authority changes.

#### Scenario: Cancellation
- **WHEN** a task-context request is cancelled while waiting for an admitted read
- **THEN** it releases its pending capacity without abandoning an owned worker and later authorized requests can succeed.
