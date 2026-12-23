## Why
A large local publication and a busy reader can stress SQLite's WAL. Operators also need precise recovery from missing built-in indexes without replacing the archive.
## What Changes
Introduce explicit, connection-scoped deferral for a local publication, bounded postcommit checkpoint policy, writer-only repair of known structural indexes, and local watcher debounce environment selection. Preserve the default publication policy, single transaction, pinned readers and no automatic source or archive mutation by readers.
## Capabilities
### Modified Capabilities
- graph-storage: writer maintenance and connection-local settings.
## Impact
Local Rust SDK, local CLI, and temporary verification fixtures. No provider batch API, cloud worker, WAL file deletion, schema bump or new MCP capability.
