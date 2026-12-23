# SCIP input discovery, diagnostic groups and versioned graph links

`run.py` invokes the unchanged Vitest declarations at upstream
`0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. The inputs are 11 guard,
6 symbol-parser and 3 phonebook bodies (20 non-parameterized invocations,
110 syntactic expectation sites). The native adapter calls the public Codeweave
CLI and the Rust SDK via its `scip_inspect` example; it never implements a
remote server, an archive flag, or a worker codec.

The source implementation passes 20/20. On .66, the native runner could
attempt two guard bodies; both refused before the original's first assertion.
The seven newly available SDK operations satisfy the original assertions for
directory discovery and six symbol-header/hash cases. The new native total
is thus 7/9 attempted, not 7/20 equivalent implementations; the two compatible
attempts still refuse loss of published compiler coverage. Eight other guard
bodies require private SQL, cloud push/probe semantics, or a JS progress
callback. Three require the SharedArrayBuffer phonebook. These eleven remain
reference-only. Each receipt records exact source and executable digests.

`discover_scip_inputs` checks the filesystem, not the contents of a protobuf.
It returns empty peers inside a directory containing a nonempty artifact;
every explicit operand must independently supply data. Input validation
is bounded. A matched leaf must be a regular, single-link file. Directory
descent uses held handles, with no redirects; final leaf/dir stamps are
rechecked. Explicit operand ancestors use host path semantics. Unix tests
exercise replacement and links; no Windows runtime behavior was measured.
Index publication separately requires actual, consistent, canonically mapped
SCIP documents and retains its previous-coverage guard.

`scip_header` keeps the supplied package version. Its normalized labels and
bounded digest are **for grouping only**; cross-repository calls still need one
exact full compiler identity, including version. `public.py` actually runs
TypeScript 6.0.3 and scip-typescript 0.6.2 in two supplier versions and one
consumer, with both a call and a function value. It checks .66 refusal vs
candidate acceptance on the same input directory, fresh vs warm graph
equality, eight rejected inputs with the original snapshot preserved, and two
different repositories exporting the *same* identity. A package version with
the same spelling may coexist; duplicated exact ownership suppresses the link.

Run offline after installing the locked producers used by verification/scip19:

```sh
cargo build --offline --locked -p cg-indexer --example scip_inspect -p spannercg --bin codeweave
python3 verification/scip_inputs24/run.py ../upstream target/debug/codeweave target/debug/examples/scip_inspect /tmp/current-bodies.json
python3 verification/scip_inputs24/public.py "$OLD_CLI" target/debug/codeweave "$SCIP19_DEPS" /tmp/compiler.json
cargo test --locked --offline -p cg-indexer --lib 'overlay::'
python3 verification/scip_inputs24/mutate.py . target/debug /tmp/mutants.json
```

The three compiled mutants target empty-only secondary operands, a lost final
identity check, and diagnostic version collapse. This is not a workspace-wide
mutation score.
