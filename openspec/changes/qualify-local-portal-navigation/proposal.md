## Why

The authenticated dashboard can show symbol occurrences, but cannot distinguish same-named definitions' actual incoming sites or expand an exact caller identity. The API already supports retained file viewing and suggestions locally, which can be exposed within the same dashboard authority.

## What Changes

Add optional, bounded caller graph and exact-ID expansion modes to the existing symbol-uses reader, and expose its viewer/suggestion operations in authenticated dashboard JSON. Verify older read-only archives using the actual pre-qualifier writer.

## Capabilities

### Modified Capabilities
- `cli-mcp`: local portal read projections and historical qualifier compatibility.

## Impact

Read-only CLI and opt-in dashboard under the same token, origin, private archive and request limits. No new MCP tool or registry service, checkout reads, installers or writes.
