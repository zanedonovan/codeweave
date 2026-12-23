# Explicit writer maintenance and watch policy

[Selected original bodies](observed.json): 22 complete declarations, 67 static expect sites. Original **22/22**; native **16/17 actually paired**. Five original-only cases (no native async/staged callback API) are retained but are not attempted or credited natively. The measured matcher counts are 90 original and 50 native. All native attempts reached at least one original assertion. 

- WAL #151 and #179 test JS Promise type/object identity and in-flight worker orchestration. The native writer performs synchronous, bounded attempts on one held connection, not a JS worker or Promise.
- WAL #239 samples inside an original JS progress callback; native deferral is verified on the actual writer before/during/after its bound publication in the supplemental tests.
- WAL #332 and #348 test a staged reference-drain callback and a paused batch loop. The native graph has one atomic publication instead of that intermediate-state protocol.
- Bulk-window #39 is one genuine raw failure: the exact upstream `idx_unresolved_file_path` SQL name is absent from the actual native catalog. No upstream-name or automatically dropped index-window emulation. The separate explicit existing-archive repair controls are green.

The other eleven WAL bodies run the actual native finite threshold, WAL byte observations, checkpoint/truncate operations and indexer on held SQLite handles. `check()` is a synchronous native maintenance attempt. A later `drain()` does not simulate an asynchronous worker; cases testing such worker identity are excluded. The five parser bodies exercise the real native debounce parser. Neither adapter nor verifier invents a graph, callback count or SQL result.

[Real CLI controls](controls.json) cover 15 checks: independent warm/fresh graph equality, rollback using an actual injected SQLite trigger failure, pinned/fresh and unrelated repos, explicit repair/incompatible catalog/noncreating missing or foreign archive, and ordinary native OS watcher notifications. The [exact previous/current watcher contrast](debounce-history.json) exercises the same command with an explicit 2000 ms window. Prior .67 published the actual new single-file symbol in 316 ms due to the small-batch shortcut. The candidate published it in 2012 ms after respecting the selected quiet window. The same test independently observes the old symbol, its removal, and the changed graph revision. Recovery interval is 3600 seconds, so periodic scanning cannot account for either. This is measured in one local fixture, not a general scheduling latency benchmark.

[Native tests](native-tests.json) also check the old actual WAL replacement error, pinned readers, nondefault 47-page interval restoration (success, exception, panic and no-op), and planner repair all-or-nothing on wrong same-name index/table. [Two selected compiling mutants](mutations.json) restore the wrong interval and accept an incompatible named index; the unchanged positive controls fail on both mutants. These are supplemental checks, not more raw upstream pass credits.

```sh
cargo build --offline --locked -p spannercg --features verification-probes --bin codeweave --example wal_maintenance_probe
python3 verification/wal_policy25/run.py --upstream ../upstream --cli target/debug/codeweave --probe target/debug/examples/wal_maintenance_probe --out /tmp/paired.json
python3 verification/wal_policy25/controls.py --cli target/debug/codeweave --out /tmp/local.json
```

The owner receipts bind the actual development executables by digest. Independent final integrated qualification remains separate.
