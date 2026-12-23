## Acceptance

- [x] Replay the 20 unchanged upstream bodies (58 static expectation sites). `verification/dispatch18/raw20.json`: reference 20/20; Rust 11/11 scanner bodies and 1/9 actual unchanged Markdown checks. Eight raw differences remain; the single pass on an absent heading does not prove display equivalence.
- [x] Check bounded/project-local explore, no unretained data, ambiguous signals do not become graph edges. `verification/dispatch18/public.json`: 21 executable controls including actual retained/unretained, stale working copy, duplicate peer, clipped body, disconnected vs connected, and unchanged SQLite edge/ref rows before/after queries.
- [x] Generate a real Rust SCIP fixture from an offline no-dependency crate; compare old and new binaries and warm no-op on identical source/artifact. See `verification/dispatch18/{producer,upgrade}.json`: true compiler-produced distinct receiver IDs, escaped Unicode and raw-keyword controls, old→new publication, warm vs fresh equality, precise callee sites. Not part of the upstream 20.
- [x] Independent read-only product review, focused core and indexer tests, and scoped fault injection. `verification/dispatch18/mutations.json`: four selected compiling mutations rejected by unchanged tests, not exhaustive coverage.

Full parity, interface-count/Markdown equivalence and release approval are not asserted by this change.
