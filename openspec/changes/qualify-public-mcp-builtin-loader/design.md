## Decisions

Use createRequire(import.meta.url) with the explicit node:sqlite builtin specifier. Do not resolve a bare sqlite package, change retention, mock the database, or bypass the owned Vitest runner. All existing held CLI, read-only database, exact source/revision, original matcher, trace and ownership fences remain.

Verify the actual Vitest import with a small bootstrap test. Local diagnostics can use the same Node version and exact Vitest dependency pins but do not qualify a different Node executable digest as the hosted pinned runtime; verify real native original bodies separately through the same existing profiles. A direct Node-only pass cannot qualify a hosted replay.
