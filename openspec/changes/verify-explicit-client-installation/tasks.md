- [x] Implement scoped read-only discovery and schema-backed registry; test path resolution, ownership, isolation and conflicts.
- [x] Replay unchanged original contracts and selected registry/ownership tests with real CLI effects; publish correct per-case source and artifact provenance.
- [x] Test Pi separately and launch the actual configured MCP with no model or external profile. Preserve all known limitations.
- [x] Validate strict OpenSpec and independently review each slice; no release qualification from isolated success.
- [x] Verify preparation makes only fixed private directories, respects the dry run and rejects symlinks, with no separate installation implied.

Implementation and consolidated real CLI tests: `6563bfe`. [28 body runs](../../../verification/installer_bodies/observed.json), [isolated native clients](../../../verification/installer_bodies/native-profiles.json), [three authority mutations](../../../verification/installer_bodies/mutations.json), [scope and red tests](../../../verification/installer_bodies/README.md). Independently reviewed; not an archive, release or complete original installer pass.
