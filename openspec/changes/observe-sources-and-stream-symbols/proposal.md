## Why
A local operator needs to distinguish an indexed copy from bytes in an explicitly bound checkout, and to scan symbols without first assembling a repository-wide symbol list.
## What Changes
Add a source observation at a pinned repository revision, a streaming metadata-only kind scan, and qualify actual local SQLite lifecycle behavior. Keep the existing default snapshot-only service and the local node display unchanged. No MCP source reader or raw SQL endpoint.
## Capabilities
### Modified Capabilities
- graph-storage: bounded source evidence and revision-pinned symbol streaming.
## Impact
Local SDK and verification only. No schema migration, Google service, arbitrary checkout fallback or claim of matching another SQL driver's schema version.
