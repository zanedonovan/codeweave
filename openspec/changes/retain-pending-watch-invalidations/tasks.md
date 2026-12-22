- [x] Integrate bounded event generations, native debounce/retry and reporting of completion vs contention in the daemon.
- [x] Replay unchanged watcher.test.ts lines 403/418,559/583/602/631,673/691 from 0be8aa4; record actual outcomes, no fake watcher API.
- [x] Prove edits during an older batch survive and repairing an invalid input allows retry before the periodic deadline, with a genuine foreground process. Verify private scope and overflow.
- [ ] Independent read-only product review and frozen verification.

Source `e9ff3fe`, independent read-only review passed. `verification/watch_pending/{observed-linux,controls-linux,mutations}.json`: eight original and eight native passes, Linux real daemon+out-of-tree repair, three isolated kills; generation/overflow/busy and DB contention tests live in Rust. Final immutable integrated validation remains open.
