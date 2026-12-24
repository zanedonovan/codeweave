## Why
The graph can contain the correct typed indexed facts while a source-view consumer still needs a compact, readable context. Expose a real opt-in Markdown presentation of those facts without changing the existing typed API.

## What Changes
- Add an explicit CLI and server startup response-format option for node and explore results.
- Render only held indexed evidence, with actual file windows, snapshot citations, pagination, qualified relations, and honest omission notices.
- Keep default JSON, opt-in source retention, tool grants, read authority and transport behavior unchanged.

## Capabilities
### Modified Capabilities
- cli-mcp: explicit indexed navigation presentation.

## Impact
CLI and official rmcp node/explore output only; no graph engine, indexing, schema, live file access, or default response change.
