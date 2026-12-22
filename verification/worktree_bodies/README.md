# Local Git worktree attribution

```sh
python3 -B verification/worktree_bodies/run.py --upstream ../upstream \
  --binary target/debug/codeweave --out /tmp/worktree.json
python3 -B verification/worktree_bodies/controls.py --binary target/debug/codeweave
cargo test --locked --offline -p spannercg --lib worktree::
cargo test --locked --offline -p cg-core --lib query_cancel
```

[16 raw original/port outcomes](observed-linux.json) and [supplemental process controls](controls-linux.json) ran on Linux, using the same developer binary identified by SHA-256. The whole-body driver checks the reference Git revision, source digest, exact four full groups, declaration lines and test counts. Eleven bodies cover local Git topology, four render local read notices and one explicitly reselects an index. The port starts a **new explicitly scoped stdio session** for that last body, not an in-place graph switch. Reads in each session reuse the real process with no Git executable on its PATH. A non-warning does not assert a nested repository was indexed.

The process controls use two checkouts at the same commit, different source symbols and two actual published revisions. They exercise same-process republish refusal, explicit restart, moved checkout/replaced directory, cross-repository queries, strict local checkout reads and HTTP isolation. No remote Git access or live source read through MCP. A Linux fixture is not certification of every filesystem, Git layout or platform.
