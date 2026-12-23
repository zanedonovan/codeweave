# Local class declarations, not observed executions

From pinned upstream `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`, replay the four complete receiver suites (29 old runtime invocations of 9 test declarations) plus the three real source projects of “Same-name method disambiguation” (#1610, #1681, #1716). The other five bodies from that group test fabricated helper contexts and were **not** executed or inferred. Both lanes use unmodified Vitest predicates; declared input IDs, zero-based array rows, original assertion counts, executable and source hashes accompany each receipt.

| Exact original tests | Reference | Native .58 | Native candidate |
|---|---:|---:|---:|
| Previous 29 runtime rows | 29 | 6 | 10 |
| Newly tested C++ instance, TS static, C++ qualified | 3 | 0 | 1 |

The four old gains are JS and TS const-local construction, TS typed formals selecting distinct same-named declarations, and TS cross-module singleton (including its local use). The new gain is *only* the TS same-file static case. Both C++ same-name cases remain failures, not approved differences. This makes 32 runtime invocations from 12 distinct sites, **3** newly attempted sites, not 32 new test declarations.

`paired.py` compares the actual public CLI and original package. `check.py` extracts the authentic original TS/JS fixture bytes without running them and compares native calls with the pinned TypeScript 5.9.3 checker's resolved signatures at receiver positions (UTF-16); class-member coordinates and caller/callee/impact directions must agree. With the optional SDK probe, the retained site and its qualifier must also match LocalGraph.callGraph on the same revision. Six authentic inputs include both actual edges of the adaptive query fixture; five controls cover a private TS2341, wrong static/instance TS2576, source-level explicit mutation, typed retarget and restoration. A typed parameter can in practice hold a structurally compatible different object: its edge is marked `possible-virtual`, not a runtime witness.

The supported source proof uses a unique local class/ordinary niladic accessible member, straight-line const initialization or one annotated receiver, or a uniquely traced named relative ESM value. Casts, dynamic members and general control flow, custom constructors and superclass dispatch are outside this scope. Known mutation and ambiguity withdraw local proof. An explicit `implements` is not a subclass or evidence that a framework ran. A class in a JS script with no module boundary is not given a made-up module identity. Dynamic effects in unindexed code are not ruled out. Only the previously supported ordinary-file grammar is eligible for selective replay: extended syntax may contribute to a full index but cannot authorize a scope-only write. The guarded selective regression test compares all published graph facts to an independent fresh logical tree while a different on-disk file is dirty.

```sh
python3 verification/local_es_calls/paired.py ../upstream target/debug/codeweave /tmp/paired.json
cargo build --locked --offline -p cg-core --features verification-probes --example graph_query_probe
python3 verification/local_es_calls/check.py ../upstream target/debug/codeweave /tmp/compiler.json target/debug/examples/graph_query_probe
cargo test --locked --offline -p cg-indexer --test esm
cargo test --locked --offline -p spannercg --test local_compatibility
```
