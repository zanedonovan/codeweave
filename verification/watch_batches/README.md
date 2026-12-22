# Watch batches and recovery

`run.py` executes five complete groups from pinned `watcher.test.ts`, unchanged apart from module transport. The 15 reference bodies pass. The native lane passes 13. At lines 278 and 338 the original waits for a watcher disabled by six failures. Codeweave instead keeps a full-repair request with bounded retry: those bodies time out **before** the later assertions. They are raw failures, not passes or proof of the later assertions. Empty pending observations do not establish freshness.

The reference uses its injected file-event seam. The native adapter sends the same fixture paths to a held-root Rust classifier and real asynchronous generation queue; supplied JS callbacks report their literal outcomes. The directory-removal body also indexes and reads the real SQLite graph through the CLI. This lane does not prove OS delivery, selective publication, or actual SQLite contention by itself.

`controls.py` exercises those separately on Linux: an ordinary TS update preserves a deliberately unobserved, out-of-directory hardlink edit (an independent full index sees it); removing a directory forces a full scan and picks up both changes. Failure of the final provenance insert also leaves the old revision, content hashes, nodes and edges intact; a pinned reader retains its old view after a successful retry. A real SQLite writer holding `BEGIN IMMEDIATE` prevents publication while the previous revision is readable; releasing it permits recovery without the periodic scan. Replacing the checkout is rejected until explicit restart. After six invalid-config failures the process remains active, and an outside-only repair is picked up on its bounded full retry. No service is installed.

```sh
cargo build --locked -p spannercg --features verification-probes --bin codeweave --example watch_queue_probe
python3 verification/watch_batches/run.py --upstream ../upstream --cli target/debug/codeweave \
  --probe target/debug/examples/watch_queue_probe --out /tmp/watch-bodies.json
python3 verification/watch_batches/controls.py --cli target/debug/codeweave --out /tmp/watch-process.json
```
The pinned reference checkout requires its built Vitest dependencies. Hashes in each receipt identify the CLI/probe and adapter actually used. [Body receipt](observed.json) and [OS/storage control receipt](process-observed.json) record the same local developer CLI (SHA-256 `2978cca1…`). Source slice: `a27e314`. Independent consolidated release evidence and other operating systems are separate.
