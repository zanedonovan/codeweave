## Why

The P191 hosted public MCP reference suites passed all 20 original cases, but both native profiles failed during Vitest module loading before any body ran. The SSR loader normalized the static node:sqlite import to an unresolved sqlite module. Direct Node smoke runs did not exercise this loader.

## What Changes

Load the same pinned Node SQLite builtin through an explicit Node require, without a package or synthetic fallback. Add a Vitest bootstrap regression and retain real indexed fixture and original body verification. No prior raw outcome, product or release gate changes.
