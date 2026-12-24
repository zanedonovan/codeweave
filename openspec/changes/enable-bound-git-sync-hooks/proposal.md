## Why

A local checkout indexed without a persistent watcher can become stale after commit, merge or checkout. Provide a deliberate, repository-local installation option, separate from daemon/MCP authority. The pinned original `__tests__/git-hooks.test.ts` has seven complete temporary-Git cases (25 static expectations; lines 50,68,78,90,102,116,129) not linked in earlier measurements.

## What Changes

A local `git-hooks ROOT --action install|remove|status` reports a plan by default. Only `--apply` with an eligible action edits the selected checkout's fixed hooks. Installation requires an already published explicit repository bound to ROOT and one canonical, existing local archive; its refresh profile lists explicit excludes and source-retention consent. It never installs hooks during setup, indexing, watcher startup or client installation.

The managed POSIX hook prefix invokes a bounded local refresh with recorded checkout and archive identity. It uses no PATH-based Codeweave dispatch, network, external hook location, automatic archive repair, credential, service token or daemon control. Uninstall recognizes only an exact managed prefix and preserves all preexisting bytes and modes, including when the original archive no longer exists.

## Capabilities

- cli-mcp: opt-in local Git event refresh and conservative reversible hook editing.
- quality-parity: seven whole original bodies with actual native CLI transport, and separate lifecycle/rollback controls.

## Scope

Linux/macOS only. Direct ordinary Git roots, default .git/hooks and a narrowly supported repository-local .husky configuration; shared linked worktrees, submodules, unknown/included/ambiguous Git configuration, external and linked paths are denied. No ambient/global Git config is inspected or altered; effective Git configuration can disable or redirect execution. No guarantee that arbitrary hooks, unavailable executable, failed refresh or unobserved working-tree changes imply freshness. No automatic external installation or modification of the user's working repository by the verifier.
