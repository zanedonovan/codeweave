# Archive replacement and authority

`run.py` runs the entire pinned upstream `db-reopen-on-replace.test.ts` twice, without rewriting the test bodies. The native lane creates a graph with the CLI and keeps a real Rust `ReadOnlyArchive` alive between SDK calls. The TypeScript adapter does not compare files or compute a search result. `sites.cjs` binds the declared titles, lines and platform predicates; the runner records skipped platforms rather than inferring a result. See [the executable lane receipt](observed-linux.json). These are SDK capabilities, not a daemon policy to follow a replacement.

```sh
cargo build --locked -p spannercg --bin codeweave
cargo build --locked -p cg-core --features verification-probes --example reopen_probe
python3 verification/reopen_bodies/run.py --upstream ../upstream \
  --binary target/debug/codeweave --probe target/debug/examples/reopen_probe --out /tmp/reopen.json
python3 verification/reopen_bodies/control.py --binary target/debug/codeweave
cargo test --locked -p cg-core --test damaged_archives archive_restore
```

The [separate Linux process receipt](observed-daemon-linux.json) uses two isolated checkouts/databases, loopback HTTP JSON-RPC and the dashboard. It checks same-file updates by named graph node; both clients refuse data after a directory swap. The substituted database and lease are hashed before and after the stale daemon exits. Replacing just the lock also latches refusal; restoring its name does not authorize the old process. A deliberate restart selects the new context and a separately chosen token. These are additional controls, not more original cases. No Windows pass, auto token rotation, or upstream socket/watchdog/WAL scheduling behavior is inferred.
