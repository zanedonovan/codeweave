## Why
A valid MCP response does not prove that installing, previewing, discovering or removing a client configuration preserves a user's other settings. Original installer tests must not be counted via synthetic state.

## What Changes
Add scoped read-only discovery for explicitly supplied Codex, Antigravity and Pi profiles. Exercise real installs and uninstalls against isolated files, and execute complete selected original installer bodies wherever possible. Distinguish declared original behavior from intentional safe differences and Pi-specific additions.

## Capabilities

### Modified Capabilities
- agent-runtime: explicit target discovery, read-only templates and safe real-client integration.

## Impact
Local CLI and acceptance tests only. No real user profile edits, instruction/approval changes, implicit installation or token evaluation.
