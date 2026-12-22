- [x] Implement held-root classification, immutable batch fences, bounded observable recovery and proof-based selective/full publication.
- [x] Replay unchanged watcher.test.ts 92,104,115; 444,465,487,523,540; 785,801,817; 278,312; 338,377 from 0be8aa4.
- [x] Verify actual host notifications, graph/lock recovery and immutable archive safety. Keep honest red assertions distinct.
- [x] Independent read-only watcher and transaction review (`a27e314`).
- [ ] Independent full frozen candidate replay and release decision (separate from the owner measurements).
- [x] Force last-step origin insertion failure in a temporary SQLite graph; compare fresh and pinned readers before failure, during it, and after repair.

Local evidence: `verification/watch_batches/observed.json` (upstream 15/15; native 13/15; two retained raw failures), `process-observed.json` (same native binary; full/scoped, pinned/fresh and recovery).
