# Original sync and workspace tests on local graphs

Run from the repository root:

```sh
python3 verification/sync_workspace/run.py --upstream /path/to/pinned/spannercg \
  --binary target/debug/codeweave --out /tmp/sync-workspace.json --strict
```

The Python runner loads Git blobs at the pinned upstream commit, determines complete literal test groups with the TypeScript compiler API, and runs unchanged Vitest code with `expect.hasAssertions()` enabled in both isolated lanes. Missing, skipped, substituted or untransportable cases fail verification. The local adapter calls the actual CLI, converts its change arrays to counts and exposes graph records; it does not calculate file differences, emulate Git/worktree enumeration, or make up expected call edges. These fixtures use real local Git initialization, commits, submodules and worktrees. No Google account, network service or model is involved.

**Counted**: 22 of 34 sync cases (filesystem change detection/publication, Git tracked/untracked, ignored tracked/unsupported, Python qualified caller preservation after edit) and all 25 workspace cases. Counts refer to passing original *test cases*, not complete query parity or general Git semantic equivalence.

**Not counted**: five sync export/retry cases (including an imported instance-member call and original pending-reference lifecycle), three rebind cases whose original initial state guesses an unimported cross-module TypeScript name, and four `sync({ paths })` cases. The native watcher performs full reconciliation, not a byte-for-byte substitute for scoped publication. No claim is made about Spanner, background watch scheduling, or continuing config-cache identity across processes. Earlier whole-public-repo incremental-versus-fresh checks and the separate native edge/caching/rollback suites remain distinct.
