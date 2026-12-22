- [x] Implement a source-free, guarded native read view and revision-local queries.
- [x] Exercise scoped graph, retained source exclusion, malformed/oversize/legacy rows, stale reads, candidate/export and cycle counterexamples.
- [x] Check the actual pinned graph.test.ts bodies in the independent complete-file runner; report exact evidence and weak upstream assertions separately.
- [ ] Independent read-only review and immutable release replay.

Evidence: [direct native controls and mutations](../../../verification/local_graph/README.md) and [32-body paired runner](../../../verification/graph_bodies/run.py). Read-only review passed; final immutable replay remains open.
