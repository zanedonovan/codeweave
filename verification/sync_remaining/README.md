# The remaining twelve original sync bodies

Run against the locked native CLI and the local checkout of original revision `0be8aa41994daa80a3f2262bed4c6ff12dc4494b` (including its locked TypeScript/Vitest tooling):

```sh
python3 verification/sync_remaining/run.py --upstream ../upstream --binary target/debug/codeweave --out /tmp/remaining.json --strict
python3 verification/sync_remaining/source_controls.py --upstream ../upstream --binary target/debug/codeweave --out /tmp/corrected.json
cargo test --locked -p spannercg --test local_compatibility selective::
```

The two test lanes execute byte-identical tests. Strict acceptance requires 9 passes and precisely three failures at **the original beforeEach line 580**, not waived/mutated assertions. TypeScript rejects the literal undeclared `greet` cross-module call with TS2304. The independent source control first proves the compiler error, then explicitly imports/reexports the value and tests real scoped move, remove and restore with a same-name decoy. That is a corrected positive, not three literal passes. Additional CLI tests compare entire GraphFile arrays against a separately indexed logical tree while the live checkout has dirty/invalid siblings.

The empty text query with very large limit in this upstream fixture means full node inventory, not fuzzy ranked results. The native adapter enumerates bounded per-path hit lists via the public CLI and verifies completeness against the actual per-file and repository counts. An oversize result is a transport failure, not a pass. The stats comparison uses actual materialized native node/edge counts. The pending-count comparison reads published eligible/attempted/pending counters; parked (tried but unresolved) is not pending, and older/manual snapshots may report unknown. No cloud components, source execution or mocking of graph answers.

Owner receipts were collected against the shared development binary tagged by SHA-256 inside each JSON; the final integrated archive is remeasured on an immutable revision. The additional executable controls exercise queried call edges (not just name hits), two simultaneous live edits, previous retention preserved on refusal, rooted descriptors/symlinks/hardlinks, full vs scoped graph equality, rollback and old receipts. This suite is 12 test bodies, not 12 new independent implementation features.
