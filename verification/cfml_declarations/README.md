# CFML declaration and component-path checks

The reference is SpannerCG commit `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. This suite executes its unchanged Vitest test bodies against the pinned original and the Rust entry points; it never runs the indexed CFML, embedded SQL, ColdFusion server or DI framework. SQLite queries inspect Codeweave's own graph, not the embedded SQL. The assertion count (83) is a static count of expect sites, not a count of dynamically passing assertions.

| Original group | Complete bodies | .61 Rust | Candidate Rust |
| --- | ---: | ---: | ---: |
| CFML Extraction | 22 | 16 | 22 |
| CFML component-path inheritance resolution | 10 | 3 | 6 |
| CFML receiver-type inference | 8 | 2 | 3 |
| Total | 40 | 21 | 31 |

The original passes 40/40. Candidate CFML product and test files are frozen at 8f640f02dd5deafe4271afa25e2982714e15b7f6; the final joint workspace is verified independently. The 22 extraction cases exercise the native raw API. The other 18 invoke the real Rust CLI on fresh temporary projects and inspect persisted graph rows through a read-only SQL view; the verifier does not synthesize project nodes, owners or relationships. The historical .61 comparison used product commit `5322e00c007f032464a4f9f633b98ff9dd9f481c`; executables and source files are SHA-bound in the receipts.

## What does not match

* Inheritance cases 61, 68, 77 and 117 expect an undocumented runtime mapping prefix to disappear (`coldbox` or `app`). No matching root directory or mapping is declared. Codeweave does not strip leading components even if doing so would find exactly one suffix.
* Receiver case 79 mixes an unqualified constructor under `handlers/` with a qualified constructor. The repository has `svc/UserService.cfc`, not a class next to the caller. The bare call stays unresolved; the separate, explicitly qualified constructor case in the CLI controls resolves.
* Case 99 includes source-supported literal `CreateObject` factory forms; the scope certificate does **not** implement factory-call binding. This is a genuine remaining capability gap.
* Case 118 uses a bare type in another directory without declaring its import. Case 148 writes a field inside ordinary `init()` but does not show that initialization ran; case 166 gives an injection name without the DI registry. None of these proves a target under the implemented static lookup.

## Additional evidence

`controls.py` opens the actual CLI graph with source retention disabled. It compares no-op, edit, ambiguity, removal and restore transitions with fresh independent indexing, including an override by a nearer component, case-colliding files, invalid access, package/private and conditionally declared members. Original inheritance case 131 reads only extends/implements, so it cannot itself rule out a false call. A separate counterexample demonstrates that `x.build().save()` used to link to an unrelated local `save()`: the current graph withholds it. A member can still be emitted as source syntax without being eligible as a cross-file target. `runtimeVerified: false` describes possible source navigation, not a guarantee of runtime dispatch, dynamic module visibility or loaded mappings. The two-file case-fold collision requires a case-sensitive filesystem.

Run against local builds (offline after Rust dependencies, the pinned WASM grammars and pinned reference's npm dependencies are ready):

```sh
cargo build --offline --locked --bin codeweave
cargo build --offline --locked -p cg-extract --example c_family_probe
cargo build --offline --locked -p cg-core --example graph_query_probe
python3 verification/cfml_declarations/run.py ../upstream target/debug/codeweave target/debug/examples/c_family_probe target/debug/examples/graph_query_probe /tmp/cfml-bodies.json
python3 verification/cfml_declarations/controls.py target/debug/codeweave /tmp/cfml-cli.json
python3 verification/cfml_declarations/mutate.py /tmp/cfml-mutants.json
cargo test --locked -p cg-extract --test template_boundaries --test template_oracle
cargo test --locked -p cg-indexer --lib resolution::cfml
```

The three selected compiling mutants only test the component path policy. These measurements do not establish whole-project mutation coverage or CFML runtime parity.
