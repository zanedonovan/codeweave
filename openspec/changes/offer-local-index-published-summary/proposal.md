## Why

Operators can select human-readable index output without interpreting JSON. Reporting run accumulators as graph totals can misrepresent unchanged indexed repositories.

## What Changes

- Add explicit Unix CLI `index --summary` over the same successfully published repository and revision.
- Preserve the existing default pretty JSON, compact JSON and quiet modes and their existing index/publication semantics.
- Do not change sync, stored graph identities, transport APIs, or the original test census.

## Impact

CLI output only; no graph derivation migration or original default-output parity claim.