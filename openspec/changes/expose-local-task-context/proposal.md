## Why

Coding agents need the existing bounded text-query task context in an MCP workflow, not just a local CLI command. Explicitly grant the same archive-only projection without broadening the ordinary catalog.

## What Changes

- Add local stdio `--task-context` for explicitly selected database and repository.
- Expose `spannercg_task_context` with exact published revision, query, and existing context bounds. Return the native indexed JSON projection.
- Preserve all ungranted, remote, live checkout, and cross-repository authority.

## Capabilities

- Modified: `cli-mcp`
