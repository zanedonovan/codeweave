## Why
The hosted macOS ARM native suite failed 11 CLI library tests while Linux native and Brew checks passed. The first Git cleanup failure poisons later Git launches in that test process. Darwin may stop exposing an exited child through `getpgid` before its parent reaps it; a missing group lookup must not be confused with lost exact child ownership. Other failed tests assume Linux-specific temporary paths, UNIX socket peer metadata after EOF, or `/bin/true`.

## What Changes
- Prove exact child ownership before group signaling; distinguish a proven exited direct child from an unverified missing group lookup, then require exact reap and group absence.
- Preserve the original operation deadline, short cleanup grace, fail-closed ownership latch, and no new signals after reaping.
- Correct portable test fixtures without weakening product watch, worktree topology or stdio admission checks.

## Capabilities
- Modified: cli-mcp

## Impact
Local Unix Git subprocess cleanup only; no new process authority, external process control, graph publication behavior, startup classification or path trust changes. Hosted macOS and Linux acceptance remains required.

## Local acceptance

The complete Linux CLI library test suite passed all 146 tests, including the previously observed macOS failure classes, the exact exited/unreaped leader and the TERM-ignoring child. These are native Linux observations. The macOS platform gate remains open until the exact candidate completes hosted native tests, and mutations that would authorize an unowned signal must not be executed.

A selected safe fault denies already-proven exited-child cleanup before any real signal. It compiled and failed the named exited-unreaped-child regression. Restored source then passed all 146 Linux CLI-library tests. The hosted Darwin gate remains pending.

Hosted native run `51772365718` on the exact P56 revision passed both Linux architectures and Intel macOS CLI-library tests (145/145). The subsequent Intel lifecycle suite failed two positive test fixtures because their trusted temporary-directory parent was an alias under `/var`. The test-only correction canonicalizes four trusted parent paths, including two equivalent source-audited fixtures; Linux lifecycle and boundary suites pass 24/24 with all negative controls retained. No product path relaxation is made. Full hosted Mac acceptance remains open.

Hosted native run `51775007626` on P59 passed both Linux architectures; both Darwin architectures passed the CLI library suite (145/145) and lifecycle/boundary suites (24/24), then failed the same stale-revision assertion in the scoped-index direct library fixture. Old local Linux execution passes with a real temporary directory but reproduces the assertion failure with the same trusted directory reached through a symlinked prefix. Canonicalizing the fixture checkout name (not the product authority) preserves the separate wrong-descriptor assertion and passes the entire 16-case local compatibility suite through the same alias. The hosted job did not log its actual error string; full Darwin acceptance is still open pending repeat.
