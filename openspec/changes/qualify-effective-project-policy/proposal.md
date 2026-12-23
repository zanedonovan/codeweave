## Why
A project can presently report one extension mapping while the scanner actually uses another. A bad alias or a disappearing symlinked configuration must not silently change which source files enter a shared archive.
## What Changes
Use one bounded project-policy reader for local inspection, scan, and incremental safety. Reject invalid or conflicting settings before reading source or publishing. Compare 24 previously unpaired original loader bodies with real inspection and a working cold/warm archive.
## Capabilities
### Modified Capabilities
- corpus-selection: normalized effective project selection.
## Impact
Existing local CLI and SDK. No remote setting or path API; no graph-schema change.
