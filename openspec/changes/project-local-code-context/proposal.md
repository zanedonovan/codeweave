## Why
A developer needs a portable, cited context report from an existing snapshot, without giving the reader access to the project checkout.
## What Changes
Expose a read-only local context report with an optional Markdown rendering of the same structured result. Use existing graph navigation, retention and redaction policy; add no MCP grants.
## Capabilities
- Modified: cli-mcp
## Impact
Local Rust library/CLI and differential tests. No database migration or default client change.
