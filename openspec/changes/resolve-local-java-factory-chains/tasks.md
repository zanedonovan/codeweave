## 1. Bound, implement, verify
- [x] Record frozen 1d543ae baseline: two of six original cases pass, four fail in the two complete Java groups (`verification/resolution_bodies/baseline.json`).
- [x] Implement scoped matching and warm/SCIP/decoy/ambiguity controls (`572ab55`, `cargo test --locked -p cg-indexer --test java_factory`, 3/3 tests).
- [x] Replay the complete unmodified Java groups: `verification/java_factory/candidate.json` records 6/6 reference and 6/6 native, matching the six entries in `verification/resolution_bodies/phase8.json` on binary SHA `431d392addda0b309303c67493851c975d1860629b05b6750356d2264809eacf`. Four selected mutation controls killed (`verification/java_factory/mutations.json`); source received independent read-only review, and final hook is `8407636`.
- [ ] Obtain independent final-product acceptance before archive.
