## Why
A literal search across all retained files is not the same as finding a definition and showing the lines that mention its spelling in graph-related files.
## What Changes
Add bounded, local symbol-use search, spelling suggestions and a safe stored-file viewer. Expose symbol uses in the optional authenticated dashboard. Do not change raw code-search or advertise a new MCP tool.
## Capabilities
- Modified: cli-mcp
## Impact
One read transaction against the selected database and repository; no external store, network lookups, project execution or checkout fallback.
