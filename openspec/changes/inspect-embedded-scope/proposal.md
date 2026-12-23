## Why
A local operator can index an embedded checkout, but currently has no safe way to inspect or merge its opt-in setting without editing the project JSON manually.
## What Changes
Add explicit, bounded inspection and opt-in for one selected checkout, using the existing confined Unix config transaction. Qualify effects on discard/refresh through actual full re-index regression cases.
## Capabilities
### Modified Capabilities
- corpus-selection: local embedded-scope inspection, dry-run and mutation.
## Impact
Local operator CLI only. No MCP write or path input, provider, stored source or graph migration.
