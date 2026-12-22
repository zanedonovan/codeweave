## Why

Common root/subtree spellings currently yield empty listings even when files are indexed. Equal symbol names in distinct directories produce an ambiguity list, but callers must make separate requests to inspect each definition.

## What Changes

Normalize lexical file prefixes purely inside the selected graph. Return bounded independent groups of callers, callees or impact for ambiguous definitions; keep existing single-root result shapes. An explicit unmatched file is not permission to search another scope.

## Capabilities

- Modified: cli-mcp

## Impact

Public CLI and MCP read contracts. No live filesystem access, storage schema, installation or publishing change.
