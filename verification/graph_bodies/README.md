# The 32 pinned local graph bodies

`graph.test.ts` at `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. [Result](observed.json): **32/32 original and 32/32 Rust**, 62 static expect sites. Five cases (original lines 279, 293, 306, 327, 341) were already linked, so there are **27 newly paired bodies**, not 32 new cases. Both Vitest lanes enforce `expect.hasAssertions()`: 14 declarations can otherwise pass before a single assertion. Line 445's two expect sites loop over four files; static sites are not a runtime assertion count.

* **25 indexed source cases.** The unmodified original four-file TypeScript setup runs in both lanes. Native uses the direct CLI writer, source-free local SDK for query algorithms, or established public CLI for callers/callees/impact. The two fixture-only helpers (kind lookup, total node count) lift actual stored facts. Maps/arrays adapt representation; no expected edges, distances, names or absence rules are computed in JavaScript.
* **Seven supplied graph topologies.** The source test gives `GraphTraverser` opaque getters rather than the node array. The adapter enumerates the whole connected component in *both* directions without passing traversal kinds, direction, radius or limits. The inputs (including parallel occurrences) are written to a new disposable SQLite DB through normal `Store::replace`; actual Rust computes the answer. These are purposely not extraction tests.
* **Twelve stronger queries** on the exact same pinned four-file writer: [concrete results](source-observed.json). They include the actual `processValue → formatValue` shortest path, nonexistent reverse path, superclass and interface, descendant, containing class/method, useful reference, file dependencies, acyclic graph, unreferenced local helper versus exports/callees, and positive metrics. These are semantic controls, **not additional unchanged original bodies**. The original hierarchy test checks only the focal type; its source's shared visited set can suppress descendants. Rust traverses the actual ancestors and descendants independently, but does not expand unrelated siblings through a common parent.

The original connected-path check accepts null, unreferenced only asserts an array and nonnegative length, and no-cycle checks only that an array was returned. Rust's independent boundary cases validate the missing behaviors: a strict root-inclusive limit, actual directed cyclic path, DFS reopening on later shorter routes, parallel sites, a late omitted possible-virtual edge vs a valid separate path witness, explicit byte-budget refusal on repeated long names, and immutable safe source-free projections. A partial indexed graph cannot prove the absence of a runtime dependency. SDK `navigate` is local; it is not a new MCP tool or a promise of complete graph analysis on arbitrarily large workspaces.

Six scoped compiled mutations were killed on immutable `58cdf4d`: parallel sites, vertex cap, later shorter DFS, incoming type hierarchy, path-kinds and silent edge truncation; [individual results](mutations.json). This is not a global mutation or coverage percentage.

## Reproduce

Use the pinned original with its dependencies/build and Node SQLite available. From this checkout:

```sh
cargo build --locked -p spannercg --bin codeweave
cargo build --locked -p cg-core --features verification-probes --example graph_query_probe
cargo test --locked -p cg-core --test contract_boundaries
python3 verification/graph_bodies/run.py ../upstream target/debug/codeweave target/debug/examples/graph_query_probe /tmp/paired-graph.json --strict
python3 verification/graph_bodies/source_controls.py ../upstream target/debug/codeweave target/debug/examples/graph_query_probe /tmp/graph-truth.json
python3 verification/graph_bodies/mutate.py . HEAD /tmp/graph-mutants.json
```

Receipts pin the CLI and SDK bridge independently. Re-run both binaries on the integrated immutable release. These checks do not measure tool latency or token use.
