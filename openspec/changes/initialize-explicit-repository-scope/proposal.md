## Why
A valid archive with no named repository is not an initialized empty repository. Operators need to initialize and clear one selected local scope without accidentally treating an unknown ID as empty.
## What Changes
Introduce explicit unindexed repository creation and compare-and-swap clearing, truthful time/state reporting, and bounded revision-bound publication accounting where a full scan actually observed it. Keep archive-only setup, unknown-scope errors, atomic publication and opt-in retention unchanged.
## Capabilities
### Modified Capabilities
- graph-storage: initialized versus published state and scoped lifecycle.
## Impact
Local SDK and explicitly selected CLI writer operations. Existing SQLite schema and read-only MCP graph scopes. No implicit delete/recreate, server write or filesystem access.
