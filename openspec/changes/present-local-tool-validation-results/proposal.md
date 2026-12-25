# Opt-in local tool validation error results

## Why

Some local agent clients expect application argument rejections as MCP tool error results rather than protocol invalid-params errors. The current ordinary authorized-tool validator already rejects these invalid values safely; compatibility requires a different presentation, not weaker validation.

## What changes

Add explicit local stdio `serve --tool-validation-result`. For an already-authorized ordinary tool only, present a rejection from the existing application argument validator as a tool result with `isError: true` and one safe diagnostic text item. Do not execute the query, admit a worker or open the graph. Preserve default protocol errors and all other boundaries.

Target the eight selected original input-limit and seven selected security declarations with real old/default/opt-in replay. Report compatibility observations separately from default raw parity.

## Impact

Local stdio argument handling, its explicit startup flag, focused validation tests and documentation. No new tool, graph, source access, remote or installer grant.
