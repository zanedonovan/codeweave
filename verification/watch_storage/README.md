# Local watcher and SQLite replay

Four clean upstream Vitest files; exactly 20 unchanged tests in six complete describe groups. The reference uses its JavaScript/SQLite implementation. In the native lane:

| Original group | Native boundary |
|---|---|
| FileWatcher → SpannerCG integration (3) | An actual `codeweave watch` subprocess, readiness after native registration, read-only writer status, signal and process exit. Two lifecycle tests request an inert JS watcher; the adapter starts the real native watcher even in those cases. The third edits a real file and checks the published symbol. Reconciliation is 3600 s; the upstream deadline is 8 s. |
| watchDisabledReason (7); FileWatcher honors the watch policy (1) | Seven explicit input classifications against the native policy function; one actual CLI startup refusal. Simulated WSL classification is not a WSL runtime test. |
| Connection PRAGMAs (3); second reader during an exclusive writer (1) | Two long-lived `cg_core::Store`-initialized native SQLite connections, not Node SQL. The nondefault verification probe moves the actual native handle into a fixed operation loop; its limited raw operations exist only in the probe, not the public CLI or MCP service. The unchanged lock test checks an empty committed graph and a sub-second read, not performance under application load. |
| node:sqlite backend (5) | CLI `archive-info`, `index`, `status`, name search and source-backed directed incoming calls. **One literal assertion deliberately remains red**: this uses `rusqlite`, not `node-sqlite`. The search returning the named node does not establish a particular SQLite query plan. |

[Original/native results](observed.json) (20/20 vs 19/20), [additional Linux process controls](controls.json). The latter changes the same file through a hardlink **outside** the watched directory; the live watcher retains the previous graph for the observation window. A write **in** the checkout then wakes the watcher and publishes both changes. It also checks the correct call site, a noncalling same-name decoy, graceful shutdown, manual sync, failure before archive creation and disabled-over-force precedence. [Two source mutants](policy-mutants.json) inverted disabled/force precedence and broadened the single-letter drive matcher; each failed its designated real Rust test. These are isolated policy mutations, not a workspace mutation score. No unsupported Watch callbacks, WAL deferral valves, FSEvents or cloud behavior are inferred.

```sh
cargo build --locked --bin codeweave
cargo build --locked -p cg-core --example watch_storage_probe --features verification-probes
python3 verification/watch_storage/run.py --upstream ../upstream --cli target/debug/codeweave \
  --probe target/debug/examples/watch_storage_probe --out /tmp/paired.json
python3 verification/watch_storage/control.py --cli target/debug/codeweave --out /tmp/linux-controls.json
```

`--strict` demands literal 20/20, so it fails on the actual driver name. Missing/changed reference source, missing identities, skipped original bodies and missing native transport must not become passes.
