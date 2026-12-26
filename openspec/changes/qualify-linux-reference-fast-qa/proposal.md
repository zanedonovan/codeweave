## Why

Reference QA currently waits for all four native build matrix entries before measuring the Linux x86_64 archive. Slow or canceled unrelated platform jobs delay the source and local parity diagnostics.

## What Changes

- Add explicitly scoped Linux reference QA artifact custody separate from the complete native release artifact set.
- Reuse the actual packaging verifier for a single current-attempt Linux archive and an exact dedicated QA checksum/identity stamp.
- Later, route an explicit Linux-only reference QA push to existing reference and local replay drivers; the tag/manual release paths retain all four native targets and existing gates.

## Impact

Quality diagnostics and CI latency only. This does not authorize a release, replace platform qualification, invent missing checksum rows or claim measured speed until an actual run.
