# C++ and Objective-C dispatch identity

The paired probe runs the pinned upstream CLI and the local Rust CLI over the **same literal sources** from three C++ tests in upstream `__tests__/frameworks-integration.test.ts` and one Objective-C test in `__tests__/extraction.test.ts`. Input hashes and the exact binary hash are recorded. Fixture source is inspected, never compiled or executed. Keys use file, qualified name, type, start and end line for *both* endpoints; the probe compares all calls/imports (including intra-file) plus cross-file references. It deduplicates by endpoint, not by call site, and is not an exhaustive compatibility test.

| Pinned test | Original endpoints | Frozen f8a0bbf matched | Current matched |
| --- | ---: | ---: | ---: |
| typed field pointer | 3 | 0 | 3 |
| return/initializer + competing same-name method | 3 | 0 | 3 |
| virtual base and concrete subclass | 2 | 1 | 2 |
| Objective-C selectors and imports | 6 | 0 | 6 |

No port-only endpoints on these four comparisons. One Objective-C import links to a *local import declaration* with the literal system header spelling, not an indexed SDK file. Full JSON lists missing/extra sets, not just totals.

**Evidence and limits.** C++ binds a direct `ptr->method(...)` only when the pointer is a declared member of the calling method’s actual visible class, a unique compatible-arity declaration exists on the named class, and one matching definition is indexed against that header. Virtual overrides require the real direct base and its virtual method to be non-final and matching non-static signatures; the child’s `override` keyword is optional. The synthesized upstream-compatible `calls` edge is labeled `dispatch: possible-virtual`. This is a static candidate relation, not evidence that a call executed. No general C++ overload/conversion resolution, templates, namespaces, transitive includes, arbitrary preprocessor/macro expansion, inherited fields, compilation databases or runtime receiver identity. For semantic compiler resolution use trusted SCIP data. For Objective-C, direct quoted imports, visible declared class and unique implementation constrain linking. The dispatch key includes class/instance sign and the whole selector; literal class receivers, `self`, and simple declared pointer parameters are supported. Computed receivers, dynamic dispatch, categories and external SDK bodies are not resolved. A symbol returned by the independent generic resolver is not certified by this bridge. Tests include unrelated, shadowed, default/variadic and duplicate definitions.

From a checkout with the pinned original built (Node development dependencies installed) and Rust toolchain ready:
```sh
cargo test --locked --offline -p cg-indexer --test cpp_links
cargo build --locked --offline --bin codeweave
python3 crates/indexer/verification/cpp/probe.py ../upstream target/debug/codeweave /tmp/cpp-objc.json
python3 crates/indexer/verification/cpp/mutate.py --root . --target target --output /tmp/cpp-objc-mutations.json
```
`before.json` and `after.json` are independent runs against the same pinned upstream CLI. Selected mutants run in an isolated crate; only a failing targeted test after a successful compile counts as a kill.
