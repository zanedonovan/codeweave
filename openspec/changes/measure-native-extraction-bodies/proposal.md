## Why
Comparing saved raw extraction tables does not execute the original expectations, including negative assertions. Exercise intact original extraction suites against the public native Rust extraction library to establish which source-local behavior matches; do not treat them as CLI integration.

## What Changes
- Add an optional verification-only stdin/stdout adapter of Codeweave's real language detector and extraction API, with no expected-answer lookup.
- Replay byte-identical pinned Vitest files using isolated reference/port lanes. Declare the original describe blocks in advance. Preserve genuine failures without hiding failing cases.

## Capabilities
### New Capabilities
- None.
### Modified Capabilities
- `quality-parity`: immutable original-body evidence for source-local extraction.

## Impact
Test-only bridge and evidence. No new production graph behavior, cloud service, SDK promise or CLI compatibility claim.
