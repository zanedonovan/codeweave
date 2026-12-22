## Tasks
- [x] Implement writer-only native checkpoint and size guard with reader preservation and no automatic bulk deferral.
- [x] Run all 9 original bodies in three complete groups on both engines. Track synchronous vs worker implementation explicitly.
- [x] Independently verify read-only MCP/CLI do not heal, corrupt/foreign DB not modified, retained source/revision, pinned reader + retry, and genuine SIGKILL recovery.
- [ ] Independent immutable replay before acceptance.

[9/9 reference and native](../../../verification/wal_bodies/observed.json), [actual CLI survivor/foreign controls](../../../verification/wal_bodies/controls.json), and native pinned-reader/alias tests in crates/core/tests/cancelled_publication.rs. Independent full workspace release replay remains open.
