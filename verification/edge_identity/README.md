# SQLite edge identity

This compares the six unchanged bodies of `edge identity uniqueness (#1034)` in
the pinned upstream `db-perf.test.ts` with the native library publication path.
The adapter supplies raw records to the real store and inspects persisted rows.
For separate insert calls it republishes the prior snapshot plus the requested
records; this is not a claim that Codeweave exposes the upstream insert API.

| Contract | Reference | Native before | Native after |
|---|---:|---:|---:|
| Exact duplicates, including repeat inserts and missing coordinates (3 cases) | 3 | 0 | 3 |
| Different source coordinates survive (1 case) | 1 | 1 | 1 |
| The original SQL index exists under its literal name (1 case) | 1 | 0 | 0 |
| Different metadata collapses to one row (1 case) | 1 | 0 | 0 |
| **Passed of 6** | **6** | **1** | **4** |

[Baseline](before.json) and [candidate](observed.json) identify the source,
entry points, binaries and individual assertions. The last two native assertions
are failures, not waivers. We keep distinct provenance, JSON metadata and
absent-vs-zero coordinates. The native mechanism normalizes writes per repository
and contributing file, not via a global SQL constraint. It does not repair
historical archives on read: publish a new snapshot to apply the policy.

The two `graph_store` regression tests exercise both stored file facts and the
queryable graph: 128 exact duplicates plus a second target, different evidence
and owning files/repositories, repeat publications and transaction failure.
These assertions are separate from the six original bodies.

```sh
cargo build --locked -p cg-core --features verification-probes --example edge_identity_probe
python3 verification/edge_identity/run.py --upstream ../upstream \
  --probe target/debug/examples/edge_identity_probe --out /tmp/edge-identity.json
cargo test --locked -p cg-core --test graph_store
```

The optional `--strict` exits nonzero while any raw upstream assertion fails.
