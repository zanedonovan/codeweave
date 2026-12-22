## Why
A client cannot distinguish added and modified files from raw extraction misses. Ignored workspace discovery also needs a predictable bound and the same scope as indexing.
## What Changes
Expose a read-only real source delta and a directory scope inspector. Reuse scanner and published graph metadata rather than executing project commands or requiring Google.
## Capabilities
### Modified Capabilities
- `graph-storage`: local change preview and exact publication delta.
- `corpus-selection`: bounded opt-in embedded repository discovery and scope classification.
- `quality-parity`: run selected complete unchanged sync and multi-repository Vitest groups in both engines.
## Impact
Local Rust library/CLI; compatible additions to JSON. No background scan, credential, network, schema or hosted service required.
