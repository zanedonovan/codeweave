## Why
Common version/help spellings and read-command scope should be discoverable without a checkout. Upstream CLI and MCP tests also assume a shared instance, colored human output, or an active watcher. Those assumptions need measurement, not emulation.
## What Changes
Expose native version aliases, plain output and explicit no-watch serving. Test seven read commands and initialized MCP sessions alongside unchanged upstream process suites.
## Capabilities
### Modified Capabilities
- cli-mcp: local entry point selection, presentation and read-only initialization.
## Impact
CLI argument handling only. No schema, protocol, discovery, dependency or authority change.
