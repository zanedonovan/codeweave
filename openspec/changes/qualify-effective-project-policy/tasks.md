- [x] Compare all three pinned loader describes before and after the shared parser: include-config 57,61,66,71,76,81,94,105; exclude-config 48,52,57,62,67,72,79,90; extension-mapping 67,71,76,81,86,91,96,101.
- [x] Implement normalized bounded policy and nofollow config acquisition, retaining explicit strict differences.
- [x] Test real warm-vs-fresh index, old reader, metadata-only retention and unsafe/malformed/ambiguous settings, cancellation/handle or archive path controls when relevant.
- [ ] Independent immutable replay and final acceptance.

Local evidence: [loader bodies and replay commands](../../../verification/project_policy/README.md), [native outcomes](../../../verification/project_policy/candidate.json) and [same-binary SQLite controls](../../../verification/project_policy/controls.json). Native 14/24, pinned reference 24/24. Linux exercised; the 10 strict refusals remain raw nonpasses. Independent aggregate acceptance is still open.
