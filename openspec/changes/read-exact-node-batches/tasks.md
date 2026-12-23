- [x] Implement scoped safe batch SDK and local status.
- [x] Replay unchanged db-perf 62,70,79,83,96,169,201,217,244,248,254; sqlite-backend 36,43; status-json 64,81,90. Disclose JS-only expectations and actual version/driver differences.
- [x] Run named two-connection/corruption/rollback/reader-reuse/cancellation and real CLI status controls.
- [ ] Independent immutable replay and final acceptance.

Evidence: [16 paired source bodies](../../../verification/batch_reads/observed.json), [actual CLI controls](../../../verification/batch_reads/controls.json), and [five native contract tests](../../../crates/core/tests/support/batch_checks.rs). Eight raw mismatches remain; see the [scope and reasons](../../../verification/batch_reads/README.md).
