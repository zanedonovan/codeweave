- [x] Prove source/target type and supported declaration signature, qualify possible dispatch in public navigation and reject unsupported/ambiguous targets.
- [x] Compare actual full sync and fresh publication after add, source move, relationship removal; exercise source-scoped negatives, replacement and compiler ownership.
- [x] Run all unchanged suite bodies, independently check javac where available, and obtain read-only review. Do not equate candidates with observed invocation.

Owner receipts: [three literal bodies](../../../verification/java_dispatch_sync/phase12-owner.json), [old native baseline](../../../verification/java_dispatch_sync/phase11-baseline.json), [JDK source controls](../../../verification/java_dispatch_sync/source-owner.json). Independent source review approved the implementation in `83be11e`. Owner receipts identify a shared development binary by digest; independent combined-release gates are separate.
