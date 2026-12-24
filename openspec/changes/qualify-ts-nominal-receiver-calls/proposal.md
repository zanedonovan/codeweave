# Qualify TypeScript nominal receiver calls

## Why
The pinned original local SQLite fixture from spanner-store.test.ts:314 has two receiver call relationships absent from the Rust graph, despite all 13 declaration identities and the two underlying call references being present. Correct the source resolver, not the query layer.

## What changes
- Add a bounded full-index source certificate for ordinary TypeScript construction and inherited instance-method navigation.
- Qualify recovered edges as possible virtual dispatch, with exact source sites and no direct-execution claim.
- Preserve compiler authority, raw extraction, current query contracts, and the existing narrow selective replay profile.

## Non-goals
No compiler or JavaScript runtime dependency in Codeweave, no project execution, no generic TypeScript typechecker, no global short-name matching, no provider-backed whole-body test credit, no release or token-savings claim.
