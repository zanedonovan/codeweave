## Why
A standalone stdio process can wait indefinitely with an open, idle input pipe. A shared bridge can contact its remote server before a local client exists.
## What Changes
Bound initial inherited POSIX pipe and connected local stream-socket readiness without consuming input. Keep all protocol parsing in the official MCP SDK; defer remote bridge startup until local input or EOF.
## Capabilities
- Modified: cli-mcp
## Impact
Standalone stdio only; no HTTP, writer lifecycle, process supervision, or active session changes. Explicit zero disables the guard. Malformed bounded timeout settings fail closed on eligible inherited descriptors. Node/libuv child stdio uses a connected Unix stream socket on the measured host.
