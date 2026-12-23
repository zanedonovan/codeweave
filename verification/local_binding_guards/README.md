# Source-owned local call navigation

Fixed reference: SpannerCG `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. Reviewed source checkpoint: `16fb2e0e9cf5497665fbf6ea69055da7ac314912`.

## Independent observations

- The exact 23 selected reference tests executed unchanged and passed 42 actual assertions. Nineteen resolution bodies and one PHP property-confidence body inject a matcher context rather than exercise Codeweave's actual source graph. The three original path helpers test a lexical string transformation, not indexed path authorization. These are **23 reference-only results, zero new paired whole-body credits**.
- The frozen .67 graph incorrectly attached ten real TS bare call sites to the top-level `callback` function, despite nearer binding ownership verified using the TypeScript compiler. The candidate attaches **none** of those ten false edges. Real direct, arrow, nested, non-shadowing property-write, and lexical-scope exit controls retain their source-backed edges.
- A second real-source corpus has four compiler-rejected calls (class, enum, namespace and named class expression have a nearer noncallable value name). The reference product .67 attached all four to an unrelated outer function, while the candidate attaches none. These inputs are valid parser syntax, not successful type-checked programs. A type alias and an interface do not shadow the runtime value; positive neighbors retain the original graph relations.
- 501 real same-name ES modules are indexed, not supplied by an injected matcher array. The compiler and graph agree on the explicitly imported function in module 500 and the absence of a decoy target for the unbound receiver. The compiler-resolved static alias `Chosen.init()` remains unresolved in **both** .67 and the candidate; it is not credited. A separate >11,000-byte source line retains the real direct callable while shedding the old false parameter-shadow edge. This is not a scanner-time or matcher-threshold benchmark.
- Full and eligible source-free selective publication are tested with edits and restoration, warm/fresh equality, no-op cache reuse, source-free storage and rollback on invalid syntax. The exact same-file graph is suppressed when its file is SCIP-covered. Imported-call controls preserve the actual existing policy: source-covered empty document suppresses the heuristic; a target-only empty document retains the uncovered source's real import. These are not assertions about missing compiler symbols, callback runtime identity, or a full JavaScript binder.
- The independently verified PHP 8.4 distribution confirms the real promoted property's nominal type and method visibility using compilation and Reflection over authored inert declarations. The current CLI retains the public Greeter target and does not invent the private decoy. Public indexed prefix queries verify slash/backslash and empty prefixes, and reject parent, drive and network paths.
- Indexer library tests: 63/63; ESM integration: 11/11. The sampled mutation check compiles the actual lexical guard and its shared helpers with pinned Tree-sitter grammars and actual graph facts from the previous product. Three independently selected faults (parameter binding, function-scoped var, and runtime class/enum/namespace bindings) are each detected by a distinct witness. This is not a workspace-wide mutation score.

## Replay

Run from the root with a clean pinned upstream checkout (`UP`), its installed locked Node dependencies, Rust, Python 3.11+, and an authenticated PHP distribution directory (`PHP_DIST`; exact archives and unpacked checksums verified using `verification/php_members21/compiler.py`). Set `OLD` to the immutable .67 Codeweave CLI and `CLI` to the built candidate; use an ordinary disposable output directory `OUT`.

```sh
python verification/local_binding_guards/original.py "$UP" "$OUT/original.json"
python verification/local_binding_guards/controls.py "$UP" "$OLD" "$PHP_DIST" "$OUT/before.json" --legacy
python verification/local_binding_guards/controls.py "$UP" "$CLI" "$PHP_DIST" "$OUT/after.json"
python verification/local_binding_guards/limits.py "$UP" "$OLD" "$OUT/limits-before.json" --legacy
python verification/local_binding_guards/limits.py "$UP" "$CLI" "$OUT/limits-after.json"
python verification/local_binding_guards/mutate.py "$OLD" "$OUT/mutations.json"
```

All sources used by these controls are authored fixtures; no target application's code is executed. All receipts identify the actual binary, verifier and source observations. The new guard only restricts an existing bare-call navigation relation; the certified ID is not a new binding authority for arbitrary receivers, unresolved callback values or external files.
