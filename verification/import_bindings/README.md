# Import spellings, static type navigation and file dependencies

Original SpannerCG `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`; Rust baseline `10e5f3c`, reviewed product `9ba39bac0c27680b6ddcd744a6c669058eb08680`. This is a fixed source corpus, not whole-language or runtime parity.

**[Baseline](baseline.json): 48/53; [candidate](candidate.json): 51/53; original: 53/53.** Eleven complete `extraction.test.ts` describe groups: Python/Rust/Go/Kotlin/C#/PHP/Ruby imports, TS import and re-export dependencies, Python dependency queries, Go cross-package literals and Java annotations. 42 bodies call the extraction library; 11 create real projects, run the CLI/atomic resolver and query persisted graph facts. 42 of 53 had previous raw parser evidence only; 11 were previously unpaired. The verifier checks the *original complete test body*, not just its extracted names. The port adapters return actual library results or read-only native graph rows and do not synthesize expected edges.

| Newly passing case | Source evidence and limit |
|---|---|
| `8802`: `from . import certs` | With an inert package initializer and a unique indexed sibling, the importer depends on that **file** even when it republishes an unknowable external member. Explicit aliases retain the original local site. No external `where()` body or call invented. Decline a populated initializer, multiple candidate paths or relevant SCIP ownership. |
| `8893`: `(*Wrapped)(x)` | A declaration reference to the unique same-directory, same-package type. Not a call and not proof the conversion type-checks. The literal's `*int` → `*struct{N int}` fails Go compilation; an explicitly repaired matching underlying type compiles. The guard abstains on imports, other same-name uses, filename/build constraints and conflicting/covered types. |
| `9046`: `@MyAnno` | Actual Java annotation declaration and exact annotation use on each class/field/method. Refuses an ordinary interface, ambiguous FQN, inherited/nested shadow risk, differing source directories or imported scope. Not classpath resolution or annotation processor execution. |

Two actual red original assertions:
* **8764:** `pkg/bar.py` imports `from foo`, but only `pkg/foo.py` exists. Python’s finder does not see that file with only the repo root, but does with `pkg` explicitly on the import path. The source does not identify which launch is intended. A source-corrected `from .foo` with package initializer obtains the file dependency.
* **8911:** Go compiles `init(){ API = jsonApi{} }`; a same-spelled incompatible implementation is rejected. Compatibility plus that explicit assignment is genuine source evidence, but the original fixture has no `API.Marshal(...)` invocation. Codeweave does **not** add the expected reverse `api.go → json.go` dependency. Modelling source-backed registrations as a separately typed relation is a future possibility. This is a raw mismatch, not a claim that the original analysis is useless.

[Five literal original projects](controls.json) were also checked through actual fresh and cache-reusing CLI processes, with separate edited/negative cases, Go/JDK compilation and Python finder checks. No analyzed program was launched. Both checked-in parser and resolver tests include Unicode coordinates, compiler-index ownership, wrong package, type-vs-function shadowing and duplicate providers. No full coverage or new targeted mutation score claimed for this slice.

**[Independent C++ compiler controls](cpp-compiler.json) and [the distinct older ten](prior-ten.json).** All six of seven compiler-valid free-function examples now produce the named function (formerly five). The C++ source-shape rule can remove a listed underscore-prefixed inline spelling before a complete, simple free definition at translation-unit scope. It does not evaluate macro definitions, rewrite invalid free cv-qualified declarations, or repair general preprocessor contexts. The other literal `_FORCE_INLINE_ String get_name() const` fails as a free definition but compiles as a real class member. The mixed original body at line 3979 still fails, so the separate ten remain **9/10**, not 10/10. The unchanged raw parser multiset suite remains **245/260**, not part of the 53.

```sh
cargo build --offline --locked -p spannercg -p cg-extract -p cg-core --features cg-core/verification-probes \
  --bin codeweave --example c_family_probe --example portable_body_probe --example swift_objc_probe --example graph_query_probe
cargo test --locked --offline -p cg-indexer --lib import_evidence
cargo test --locked --offline -p cg-extract --lib
cargo test --locked --offline -p cg-extract --test vitest_source_oracle -- --nocapture
B=target/debug
python3 verification/import_bindings/run.py ../upstream "$B/codeweave" "$B/examples/portable_body_probe" "$B/examples/graph_query_probe" /tmp/import-bodies.json
python3 verification/import_bindings/controls.py ../upstream "$B/codeweave" /tmp/import-controls.json
python3 verification/c_family_rules/compile.py ../upstream "$B/examples/c_family_probe" /tmp/inline-compile.json
python3 verification/swift_objc/extraction.py ../upstream "$B/examples/swift_objc_probe" /tmp/prior-ten.json
```
