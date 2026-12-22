## Why

An agent considering a change can find a direct caller but cannot tell from one explore response which test files call through it. A matching filename or a broad reference is not proof of a call, and a static graph is not test coverage.

## What Changes

Add optional, bounded, location-only evidence from incoming indexed calls for selected search roots to the existing structured explore result. Preserve the existing source, privacy and total response-byte budgets. Do not select a different project or run tests to build this section.

## Capabilities

- Modified: cli-mcp

## Impact

Local snapshot query only, including MCP consumers of that same query. No schema migration, installation, network, token measurements or release.
