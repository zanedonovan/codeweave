# Batch lookup, publication and local status

The [unchanged upstream tests](observed.json) passed 16/16 on the reference and 8/16 on Rust. They cover seven complete local groups: 11 database tests, two backend-reporting tests, and three local CLI status tests. The native lane seeds temporary archives using the Rust SDK, then invokes its bounded exact-ID reads, transactional snapshot replacement, or a passive WAL checkpoint on the same held connection. Original additive writes are translated to full native publications. Two specific out-of-band fixture mutations update the normalized SQLite row and its stored graph facts. There is no general SQL endpoint. For subprocess `status --json`, a fixed launcher forwards the untouched argument vector to the actual CLI.

| Difference | Reference | Rust |
| --- | --- | --- |
| Out-of-band rename after an initial read | Returns a stale LRU entry | A fresh read sees the committed name |
| Edge with a nonexistent or deleted endpoint (2) | Skips that edge | Rejects the atomic publication |
| Maintenance after close | Ignores the call | Held-handle adapter reports the dropped archive |
| Driver label (2) | `node-sqlite` | `rusqlite`; separate runtime check shows WAL |
| Package version (2) | `0.1.19` | The Rust package's own version |

These are raw mismatches, not passing aliases. In particular, a failing version assertion prevents subsequent assertions in that upstream body. The separate [real CLI checks](controls.json) compare native CLI version to itself, validate the actual timestamp against the index run and confirm refusal on damaged and ambiguous archives. None of these authored checks increases the original raw pass count.

Run from repository root:

```sh
cargo build --locked -p spannercg --bin codeweave
cargo build --locked -p cg-core --features verification-probes --example batch_store_probe
python3 verification/batch_reads/run.py --upstream ../upstream --cli target/debug/codeweave --probe target/debug/examples/batch_store_probe --out /tmp/paired.json
python3 verification/batch_reads/controls.py --cli target/debug/codeweave --out /tmp/cli-control.json
cargo test --locked -p cg-core --test graph_store batch_checks
```
