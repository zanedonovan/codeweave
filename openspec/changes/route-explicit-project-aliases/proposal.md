## Why

A no-default local MCP reader can select indexed repositories by ID, but only one fixed project path can currently act as a lexical alias. Multi-root workspaces need an explicit way to route archive queries without opening arbitrary client paths.

## What Changes

- Add a bounded, repeatable local stdio operator option `--project-alias PATH=REPO` with an explicit database and previously published repository IDs.
- Advertise exact lexical alias selection on ordinary authorized tools only.
- Preserve the existing single-root profile, default catalog, remote interfaces, and independent revision-bound grants.

## Impact

- Affects local CLI and MCP configuration; no archive schema, graph extraction or HTTP authority change.
