# Local foundation and full pipeline

[Comparison](candidate.json) on pinned upstream `0be8aa4`: **24/24 original, 11/24 native** (69 static expectation sites). The [prior binary](before.json) also passed 11. The new writer now creates the default ignore file, but does not use a blanket wildcard; the same original body now fails at its second assertion instead of its first. These are measurements of this local transport, not a fully compatible Node SDK.

| Group | Native | Differences left raw |
|---|---:|---|
| Foundation (seven inner groups plus Query Builder) | 8/19 | #65 exact owned archive names, not a wildcard; #80 idempotent setup; #100 native error rather than original message; #259 no reader-side editing. #323,332,420,425,430,435,440: setup creates an archive, **not an empty published repository**. A query on that unknown scope is denied, not represented by invented null/empty records. |
| Integration: full pipeline | 3/4 | #187 one unqualified malformed TS file refuses the full transaction. Healthy symbols are not published from a rejected batch. |
| Unindexable tracking | 0/1 | #36 native 4 MiB parser admits the 1.54 MB comment-only input and records a file node; original expects zero nodes. |

All selected tests run unmodified in both lanes. The setup handles are process-per-operation; direct getters read the local SQLite facts in a read transaction. The graph probe uses the production read-only SDK. The native resolver runs inside index publication: the adapter reports the matched revision's reference-site total and unresolved-site count, not a separate second resolver execution. Node’s original grammar warmup remains part of the unmodified harness, not a runtime dependency of Codeweave. No opt-in source retention is enabled.

[Separate Linux controls](controls.json) index 120 connected TypeScript modules plus an entry and decoy. They require the sole recorded caller of `f0` to be `src/m1.ts:f1` (the unchanged original only checks that callers is an array), verify actual edge totals and that markdown references the entry file, and compare the old pinned and newly published graph against a separate fresh index on add/edit/remove. A refused malformed edit leaves the old graph accessible and creates no ignore file; fixing it publishes once. Empty subsequent syncs and a second 1.54 MB comment edit prove change tracking even though #36 stays red. Git checks the five exact ignore names, not an emulation of its matching rules.

```sh
cargo build --locked -p spannercg --bin codeweave
cargo build --locked -p cg-core --features verification-probes --example graph_query_probe
python3 verification/foundation_pipeline/run.py --upstream ../upstream --cli target/debug/codeweave --probe target/debug/examples/graph_query_probe --out /tmp/paired.json
python3 verification/foundation_pipeline/controls.py --cli target/debug/codeweave --out /tmp/controls.json
```

Source review also covers the real preexisting/symlink/unsafe/directory-replacement Git-policy controls and the SDK’s expanded-graph byte guard. Eight thousand genuine call sites with compact IDs and repeated long source paths exceed the graph projection budget without exhausting the input limit; status remains usable. A four-site control preserves each distinct source line. No runtime Windows or general filesystem-wide atomicity claim.
