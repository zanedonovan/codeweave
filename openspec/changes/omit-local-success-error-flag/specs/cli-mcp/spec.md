## ADDED Requirements

### Requirement: Optional local MCP success field spelling

A local stdio operator MAY explicitly select omission of the optional `isError` field on successful tool results. The server SHALL use the official SDK's typed result field and MUST retain existing content, metadata, negotiated protocol semantics, errors, and authorization. Default and remote behavior SHALL remain unchanged.

#### Scenario: Explicit success-field omission
- **WHEN** an authorized ordinary or separately granted local tool completes successfully with this option enabled
- **THEN** its result omits `isError`, without changing any other result field or the query's indexed evidence.

#### Scenario: Independent error handling
- **WHEN** a tool fails, a caller supplies invalid arguments, or an unauthorized tool is requested, with or without the separate validation-result option
- **THEN** the existing tool or protocol error response is unchanged; errors are never converted to success.

#### Scenario: Default and remote compatibility
- **WHEN** the local option is not selected or a remote HTTP, daemon or connect endpoint is used
- **THEN** the existing result shape and tool discovery behavior remain unchanged; the new option is only accepted by local stdio serve.
