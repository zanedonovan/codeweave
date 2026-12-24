## Why
Standard MCP clients may discover resource and prompt inventories even when an indexed graph service provides only tools. The current server rejects discovery instead of declaring the empty inventories it actually has.

## What Changes
Advertise empty resource and prompt capabilities through the pinned official Rust MCP SDK. Support resource, resource-template and prompt listing with empty results; retain unsupported content retrieval and subscriptions.

## Capabilities
- Modified: cli-mcp

## Impact
Adds no tool, filesystem read, resource URI authority, prompt execution, remote forwarding or repository visibility. Existing stdio, authenticated HTTP/SSE and configured bridge tool behavior remains intact.
