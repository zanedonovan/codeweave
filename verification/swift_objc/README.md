# Swift/Objective-C source navigation

**Source freeze** `a340668`, integrated cache epoch `.54` at `582ad98`; original SpannerCG `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. This is a Rust-only, provider-independent spelling and declaration slice. It does **not** link an Apple build, import a bridging header, infer runtime dispatch, or create cross-language call edges.

| Unmodified TypeScript/Vitest bodies | Level | Original | Rust |
|---|---|---:|---:|
| Swift/ObjC naming and attribute groups | SDK helper | 34/34 | 34/34 |
| Swift/ObjC bridge resolver | simulated resolver context (not a project build) | 13/13 | 9/13 |
| Swift imports | source extraction | 4/4 | 4/4 |
| C++ macro-prefixed function names | source extraction / normalization | 6/6 | 5/6 |

Full per-body assertion status, title, source line and harness/input/probe hashes are in [bodies.json](bodies.json) and [extraction.json](extraction.json). They are raw **52/57** matches, not 57/57. The four original resolver assertions at lines 107, 137, 158 and 191 of `swift-objc-bridge-resolver.test.ts` accept a guessed endpoint from mocked symbol summaries without a source-bound caller/known owner. They remain raw misses; no replacement pass or synthetic confidence is inserted. Line 3979 of `extraction.test.ts` remains a genuine raw third-party macro group miss. The normalizer-only test invokes Codeweave's actual Rust preparse pass, not an isolated upstream-compatible JS normalizer.

**What an index contains.** On clean Swift source, canonical (not raw ABI) extraction may add `objcSelectorCandidate` to an existing method/property of a top-level class. Metadata includes explicit owner ID, class/instance, complete selector(s) and basis. Missing setter on a getter-only property is intentional. Unrecognized syntax, source transformations and ambiguous selectors are not promoted. Presence of an `@objc` attribute is source evidence, not proof the compiler could export that declaration. Pure initializer spelling does not imply initializer graph nodes. The SDK provides explicit scoped `lookup`, plus `lookup_for_site` for a much narrower retained Objective-C single-statement message to the uniquely named `@objc(Name) ... : NSObject` class. Requires a genuine indexed caller, exact selector/site, receiver class/parameter type evidence and explicit owner ID. Missing retained text or these conditions returns no result. Neither function publishes a graph edge. Apple SDK, build-target membership and actual runtime were not tested.

**Controls.** The three authored regressions live in `cg-extract/tests/member_syntax.rs` (Cargo package path: `crates/extract/tests/member_syntax.rs`); the complete test executable passed 10/10 including seven older parser cases. [mutants.json](mutants.json) records three independently compiled, selected source changes killed by assertions (not a workspace-wide mutation score). `cli.py` separately exercises the real CLI and read-only SQLite on cold, cache-hit and one-edited-file states, retaining no source text. It checks declaration metadata disappears when its attribute is removed; no synthetic Swift method call is required or expected. No fixture program is executed.

Reproduce from repository root with the pinned original installed beside it:

```sh
cargo build --offline --locked --bin codeweave
cargo build --offline --locked -p cg-extract --example swift_objc_probe
cargo test --offline --locked -p cg-extract --test member_syntax
python3 verification/swift_objc/run.py ../upstream target/debug/examples/swift_objc_probe /tmp/swift-bodies.json
python3 verification/swift_objc/extraction.py ../upstream target/debug/examples/swift_objc_probe /tmp/extra-bodies.json
python3 verification/swift_objc/cli.py target/debug/codeweave /tmp/swift-cli.json
python3 verification/swift_objc/mutate.py /tmp/swift-mutants.json
```
