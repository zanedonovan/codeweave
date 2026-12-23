# Local language dependencies: unchanged tests and source controls

The pinned [extraction](https://github.com/cloudspannerecosystem/spannercg/blob/0be8aa41994daa80a3f2262bed4c6ff12dc4494b/__tests__/extraction.test.ts), [name matcher](https://github.com/cloudspannerecosystem/spannercg/blob/0be8aa41994daa80a3f2262bed4c6ff12dc4494b/__tests__/resolution.test.ts#L94) and [grammar capability](https://github.com/cloudspannerecosystem/spannercg/blob/0be8aa41994daa80a3f2262bed4c6ff12dc4494b/__tests__/pr19-improvements.test.ts#L98) suites provide 21 declarations, 64 static expectation sites, 21 invocations. Exact titles, lines and both outcomes are in `observed.json`. Ten were previously linked to a weaker projection; none was previously paired as a whole test. The scope is not a full language parity or workspace coverage score.

The unmodified reference passes 21. The earlier Rust executable passes 16, the owner candidate passes 18. Two newly passing **project** assertions exercise actual native CLI indexing and SQLite-backed retrieval: Dart's imported mixin/types (#5666), and a Delphi unit's explicit sibling form resource (#6262). The native extraction and inventory cases use the public Rust APIs, not a JS parser or synthesized graph. One test asks only for the absence of an unknown grammar; this does not implement a JS parser handle or promise cache semantics.

Three raw nonpasses remain:
- Ruby #5497 offers no source showing how the cross-file modules were loaded. No global class-to-module join.
- Ruby #5543 asserts both a bare `require` with an unspecified load path and a literal `require_relative`. Only the latter establishes the exact source-relative file; the whole test is not a pass.
- Erlang #94 calls a JS name matcher with an injected, in-memory context instead of a real repository. The native verification transport reports that operation unavailable. Existing project behaviour tests are different evidence, not replacements.

## Controls and reproduction

```sh
cargo build --offline --locked --bin codeweave
cargo build --offline --locked -p cg-extract --example c_family_probe
cargo build --offline --locked -p cg-core --example graph_query_probe
cargo test --offline --locked -p cg-indexer --lib language_dependencies::tests
python3 verification/language_bindings23/run.py ../upstream target/debug/codeweave \
  target/debug/examples/c_family_probe target/debug/examples/graph_query_probe /tmp/lang-pairs.json
python3 verification/language_bindings23/controls.py target/debug/codeweave /tmp/lang-controls.json
python3 verification/language_bindings23/mutate.py /tmp/lang-selected-mutants.json
```

The paired harness consumes the pinned checkout and its independently prepared test dependencies. Only the upstream test harness is executed, not analyzed programs. The owner comparison used unchanged source/query probe binaries from the prior frozen run, bound by digest; independent combined acceptance builds its own probes. To reproduce prior controls, use the .65 executable with `--legacy`.

The authored read-only archive observations compare 25 fresh/warm snapshots and six per-endpoint compiler-ownership vetoes, with source retention off. They distinguish CRLF and non-BMP UTF-16 columns; a real Dart target must be an unqualified, unambiguous declaration use. Import aliases, conditional or selective imports, competing libraries, type parameters and foreign qualification cannot establish it in this subset. Ruby default search paths and redefined loaders are not consulted. Delphi conditionals, mismatched units and unrelated same-named forms don't supply missing siblings. These are source-navigation candidates, not Dart/Ruby/Delphi compilation, loading or execution. Three compiled isolated mutants exercise concrete root-containment/coordinate primitives; no workspace mutation percentage is inferred.
