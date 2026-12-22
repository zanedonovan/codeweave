# Watcher scheduling

The [unchanged upstream tests](observed-linux.json) exercise the entire **debounced sync**, **pending file tracking**, and **callbacks** groups in `__tests__/watcher.test.ts` at revision `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. Both runs obey the original inert-event seams. The native lane drives the same Rust scheduler used by the real foreground daemon. The original fixture supplies success, ordinary failure or lock contention. The test bridge only delivers callbacks after the native result disposition. This does not claim that Rust exposes the original JavaScript API, uses a scoped indexing fast path, or handles Node-specific FD exhaustion.

```sh
cargo build --locked -p spannercg --bin codeweave
cargo build --locked -p spannercg --features verification-probes --example watch_queue_probe
python3 verification/watch_pending/run.py --upstream ../upstream \
  --probe target/debug/examples/watch_queue_probe --out /tmp/paired-watch.json
python3 verification/watch_pending/control.py --cli target/debug/codeweave --out /tmp/linux-control.json
```

[Linux process control](controls-linux.json): an independent fresh index sees a real config change written through an external hard link; the original checkout's directory watcher sees no event. A subsequent in-tree edit introduces invalid configuration; the daemon keeps its previous published symbol available over authenticated MCP. Repairing only through the external alias lets the retained work retry and publish a new symbol well before the one-hour reconciliation deadline. The process control checks graceful lock release. Separate Rust tests cover a same-path second generation while the first batch is in flight, unknown/full-rescan and bounded overflow, typed SQLite lock failures and suppression of retries during backoff. No pending hints are exposed remotely as source freshness.

[Three isolated scheduler mutations](mutations.json) removed a newer file generation, cleared an uncovered full-rescan marker, or reported lock contention as a successful completion. Each was rejected by its designated Rust test. This is not a workspace mutation score.
