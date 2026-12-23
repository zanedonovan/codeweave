## Why
Callers with indexed IDs need a bounded batch read without N+1 queries or accidentally mixing two revisions.
## What Changes
Introduce a source-free exact-ID read from a repository-scoped read view. Document local CLI status for an uninitialized archive, real version and published timestamp. Exercise original DB regression tests without claiming Node API, stale-cache or driver equivalence.
## Capabilities
### Modified Capabilities
- graph-storage: projected batch reads and publication evidence.
## Impact
Local Rust SDK and CLI. No new HTTP route, dynamic SQL, provider dependency or raw source.
