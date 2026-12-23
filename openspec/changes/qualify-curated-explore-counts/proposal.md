## Why

Several highly ranked declarations in one file can exhaust a small repository's explore source budget. Clients also cannot tell how many files actually contributed visible text without reconstructing the reply.

## What Changes

Bound the combined displayed source of a file under its indexed repository identity, alongside the existing total/source byte ceilings. Report counts for the compact result actually sent after pruning and optional adaptive presentation.

## Capabilities

### Modified Capabilities
- `cli-mcp`: bounded, auditable explore replies.

## Impact

Read-only local CLI and the existing MCP explore tool. No new tool, retention grant, protocol, checkout read or database migration.
