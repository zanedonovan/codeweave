# Inspect exact local SCIP inventory

## Why

The local Rust SDK exposes exact indexed nodes and edges but not the stored SCIP keys on definitions and reference records. A user inspecting an indexed archive needs to distinguish an exact key with zero, one, or several locally stored node pins without guessing an external target, reading source, or invoking a compiler.

An actual read-only SQLite baseline from the retained authentic authored Python SCIP fixture contains two source-free files, 17 nodes, 15 explicit edges and 31 stored reference rows. The 12 owner-file/key/kind groups include 16 rows with no local pin and 15 with one; none have multiple. These are stored facts, not raw compiler occurrence counts. On a verified main-byte copy of that archive, the previous SDK returned matching Stats and Files results but rejected the same valid ScipInventory request. The SQL baseline is not an SDK result.

## What changes

- Add a bounded typed `ScipInventory { paths }` selection to the existing `ReadView::inspect_index` local Rust SDK. Return selected node pins and grouped stored reference rows, with exact full keys, same-repository local pin counts and nullable minimum stored line.
- Keep existing catalog operations, published-revision/configuration guards, local snapshot, limits and failure semantics. Reject untrustworthy or over-budget data rather than return a partial inventory as complete.
- Validate against the same immutable source-free archive and independently authored SQL/SDK boundary cases. Distinguish zero local pins from external resolution, and preserve the original provider-coupled `#51` and other historical raw outcomes without new credit.

## Impact

Only the existing core local catalog SDK and focused tests change. No source reads/retention, schema or derived revision changes, indexer or SCIP ingestion changes, graph-resolution changes, new dependency, CLI/MCP/HTTP tool, or provider call.
