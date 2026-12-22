# Certified member syntax and static call navigation

The unmodified upstream resolution bodies at lines 3526/3554 (explicit C++ operators) and 3682/3723 (Kotlin companions) used to stop before any assertion. The third Kotlin body, 3704, parsed but its expected caller was missing. On the recorded native CLI all five now finish their own assertions, as on the original. The tests include receiver-type decoys, out-of-line C++ and a missing Kotlin method. The latter source is intentionally type-invalid; the index should still parse it and must not invent its target.

The C++ checker accepts exact explicit +/[] member spellings only after a same-byte control makes the whole tree clean and its unaffected ranges, fields and syntax are unchanged. The actual extractor uses the original source. Three C++ translation units in the two original projects also passed a local C++17 syntax-only compile, with no executable or fixture code run. Kotlin admits the empty-block variant of one previously scoped, byte-preserving hidden-semicolon certificate. Readback distinguishes a recovered file from a complete parse; neither recovery nor an unresolved reference alone proves a resolved graph edge.

Typed navigation is intentionally bounded. C++ tests use declared local parameter/pointer types with exact signatures, reject ambiguous/virtual methods and do not infer implicit conversions. Kotlin tests use same-file, default-package plain classes and literal companion calls/constructor arguments; imports, extension methods, classpaths and general overload resolution are not provided. The source-free cold/warm, rollback on unrelated syntax errors and exact SCIP ownership controls are in `crates/indexer/tests/native_member_syntax.rs`.

The four Objective-C bodies (4397/4426/4459/4486) are an independent comparison. All four original factories **return nil**. A written nested message can be navigated by its declared object pointer, superclass contract or instancetype, but this is not proof the destination implementation executed. We mark it `dispatch: static-selector-navigation`, `runtimeVerified: false`; `indexedFactoryBodyReturnsNil: true` means the one indexed factory body contains only a literal nil return. False means this specific evidence was absent, not a guarantee of a non-nil runtime value. The resolution deliberately abstains on categories, duplicates, unknown types, unsupported declarations, method arity, class/instance mismatch, side effects before the nested send, and exact compiler-owned files. The paired evidence records nine unchanged bodies in two separately built lanes; combine only via the final exact executable's larger replay. The project makes no token-savings or universal dispatch claim.

```sh
cargo test --locked --offline -p cg-extract --test member_syntax -p cg-indexer --test native_member_syntax --test objc_factory_selectors
cargo build --locked --offline --bin codeweave
python3 verification/member_syntax/probe.py ../upstream target/debug/codeweave /tmp/cpp-kotlin.json
python3 verification/member_syntax/probe.py ../upstream target/debug/codeweave /tmp/objc.json --objc
python3 verification/member_syntax/mutate.py --target /tmp/codeweave-member-mutation-target --output /tmp/cpp-kotlin-mutations.json
python3 verification/member_syntax/objc-mutate.py --root . --target /tmp/codeweave-objc-mutation-target --output /tmp/objc-mutations.json
```

`observed.json` and `objc-observed.json` include the binary, pinned upstream and original source digest, source test identities and separate pass/phase results.

The phase-9 mutation commands above are reproducible checks, **not an observed-mutations receipt**. The first run encountered an inconsistent shared build artifact; the other was interrupted to release that shared target. No completed mutation score is asserted here. Run mutation variants in a separate target, never concurrently against the release target.
