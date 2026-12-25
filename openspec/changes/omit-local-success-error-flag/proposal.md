## Why

The MCP schema permits successful tool results to omit the optional `isError` field. Some clients migrating from SpannerCG expect an absent field instead of `false`, even though both represent successful calls.

## What Changes

- Add an explicit local stdio option `--omit-success-is-error` that omits this field on successful tool results only.
- Preserve the existing default, tool errors, protocol errors, content, metadata, catalog and remote behavior.

## Impact

- Compatibility at the MCP result shape; no new query, source or repository authority.
