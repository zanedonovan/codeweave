- [x] Implement scoped opt-in deferral, prior interval restoration, postcommit checkpoint outcome and exact writable index repair; test real pinned SQLite readers, busy/rollback, invalid archives and paired warm/fresh snapshots. 
- [x] Add watcher debounce env selection with current default and explicit CLI priority; actual OS process checks, including explicit small-batch fix.
- [x] Replay unchanged original wal-deferral.test.ts 51,101,114,138,151,165,179,206,239,267,278,332,348,392,404,429; bulk-window-heal.test.ts39; mcp-debounce-env.test.ts22,28,35,43,50. 22 declared/runtime,67 static matcher sites. JS in-flight Promise identity, injected callback batch gates and foreign SQL index names are not simulated as native success.
- [x] Run real Rust tests, direct CLI/SDK controls, two selected compiling guard mutations and independent read-only review.
- [ ] Independent full integrated replay (keep active until accepted).
 
Owner evidence: [source/body results](../../../verification/wal_policy25/README.md), [native controls](../../../verification/wal_policy25/controls.json), [actual old/current timing](../../../verification/wal_policy25/debounce-history.json), [compiled mutations](../../../verification/wal_policy25/mutations.json).
