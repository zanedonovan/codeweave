# RTK Query and Vuex: scoped store-to-code links

These are static source relationships, with explicit `heuristic` provenance. The source program, package code and runtime store are never evaluated. The saved [paired real CLI report](observed.json) includes file hashes and both original and Rust rows.

| Case on exactly the same bytes | Pinned original | Rust | Reason |
| --- | ---: | ---: | --- |
| Original RTK Query test (arrow options, method syntax, normal/lazy query, mutation) | 5 | 5 | All natural endpoints (path, node kind, name and line range), call line, edge kind, provenance and action name agree. |
| Original Vuex test | 2 | 1 | The module-local action's destructured `commit('SET_TOKEN')` is proved. The consumer imports a **nonexistent** `./store`. No evidence authorizes the upstream cross-file `bootstrap → login`. |
| Same Vuex fixture plus `store/index.js` importing the module and registering it via real Vuex `createStore` | 2 | 2 | Both edges agree, with exactly the same endpoint and site fields; no filename-guess fallback. |

**RTK.** Accept direct top-level `const api = createApi({...})` with a value import of the exact React RTK Query package. The generated hook must be destructured after initialization from **that** API and a source-declared callable endpoint must use **its** endpoint builder and matching operation type. Generate hook spellings forward from each endpoint: if `getUser` and `lazyGetUser` both exist, `useLazyGetUserQuery` is ambiguous and stays unresolved; with only `lazyGetUser`, it unambiguously links to that endpoint. Reject overwritten keys, handwritten hook functions, unrelated objects/builders, core-without-React packages and conflicting definitions. Uses the real existing syntax-extracted endpoint rows, so factories whose definitions are not emitted (e.g. some aliased/wrapped API factories), hook re-namings, dynamic endpoint injection and infinite-query plugin variants are not claimed covered.

**Vuex.** Recognize a literal, directly exported namespaced module's `actions` and `mutations` (or a real imported `createStore` root). A local literal-string `commit`/`dispatch` must resolve through the action’s actual context parameter. An imported external store must resolve, including explicit ESM reexports, to a source-witnessed registered store. Match the registration **key**, not a directory or basename. `export *` does not export a default and ambiguous stars do not resolve. An installed module may be an explicit anonymous default object only when that exact source is proved; ordinary non-framework ESM resolution retains its old rules. Skip dynamic keys, fake packages, shadowed store receivers, root-override options, duplicates, unknown store roots and compiler-covered files. Maximum 120 unique caller/target pairs per source file.

A module-shaped object alone does **not** prove installation in a running application. Only its explicit local context-to-handler flow is modelled on that basis; unexported lookalikes are excluded. Multi-level module trees, Vuex 3 `new Vuex.Store`, runtime registration/hot updates, alias mutation outside the analysed source and template `this.$store` injection are not executed or inferred. An output edge is not runtime proof.

**Reproduction.** Native tests include colliding same-name endpoints on separate API objects, generated hook spelling collisions and declaration order, fake builder/package, re-exports, missing/actual store, warm target changes and false controls. Original literal sources captured in `crates/indexer/tests/fixtures/frontend_stores` derive from Google’s MIT [SpannerCG at 0be8aa41](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b/__tests__). Python drivers are verification-only; the application needs neither Node nor this checkout.

```sh
cargo test --locked --offline -p cg-indexer --test frontend_stores
python3 verification/frontend_stores/observe.py /path/to/built-original target/debug/codeweave --output /tmp/paired.json
cmp verification/frontend_stores/observed.json /tmp/paired.json
python3 verification/frontend_stores/mutate.py --root . --target target --output /tmp/public-mutants.json
python3 verification/frontend_stores/mutate.py --catalog-only --root . --target target --output /tmp/catalog-mutant.json
```

[Public-output mutation evidence](mutations.json): the five end-to-end Rust tests killed **8 of 9** selected faults. Removing the Vuex catalog’s export requirement survived that suite: the downstream syntax extractor does not emit a callable action node for this ordinary unpublished object, so observing the final edge set cannot detect an incorrect entry in the intermediate catalog. This first command deliberately exits 1 if any mutant survives.

The independent [catalog-boundary control](catalog-mutation.json) uses the real extractor, JS parser and ESM analyzer for two files that differ only by publishing the local object under an alias. It tests catalog eligibility itself; with the guard removed it fails. The two results have different observation boundaries and must not be added together as an overall coverage score.
