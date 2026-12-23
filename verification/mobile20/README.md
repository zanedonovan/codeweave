# Static imports and React Native source evidence

The mobile comparison runs **22 complete, unmodified original tests** against original revision `0be8aa41994daa80a3f2262bed4c6ff12dc4494b` and against the Rust SDK/CLI. There are 34 static `expect` sites. It does not create source files from a mock's method names or line numbers. Syntax inspection takes explicit caller-provided bytes and labels its records as candidates. Project-level navigation queries the actual indexed files. No package is deployed and no device, runtime bridge, native binary or network service is started.

- **React Native bridge:** 15 original cases. Eight positives pass a synthetic unresolved reference but do not supply the JavaScript source containing that call or its receiver. These **fail** in the raw comparison. Possible scope-grounded counterparts are tested separately, with actual JS and native files; no global join on `compute` or `addListener`.
- **Expo modules:** four original cases. The original source adapter returns a method for `Property("isAvailable")`; Rust returns a property. The raw `every(kind === "method")` *fails*. The SDK [defines a property on the JS module object](https://docs.expo.dev/modules/module-api/#property). Syntax candidates, including the class-name fallback, do not vouch for a loaded module.
- **Fabric:** three original cases. An imported, default-exported `codegenNativeComponent` can describe a component and direct declared props without establishing a native provider. Unsupported types, altered imports and ambiguous property declarations aren't resolved via a global fallback.
- **Historical SCIP:** `scip-adapter.test.ts:275` is a repair, **not** an additional body. Relative static ESM declarations in a compiler-covered file can yield a distinct repository-local `file → imports → file` edge. The edge has `provenance: "syntax"`; its literal source range is independent of every compiler ID and occurrence. It is not a statement that a JS loader executes the import. Dynamic imports, external aliases, export-from and ambiguous/missing files remain out of scope. An explicit `import type` declaration is labeled; mixed/inline type specifiers do not claim runtime loading either.

## Reproduce

From the repository root, offline after toolchains and pinned source are available:

```sh
cargo build --offline --locked --bin codeweave
cargo build --offline --locked -p cg-indexer --example mobile_inspect
cargo test --offline --locked -p cg-indexer --test native_mobile --test rn_events
cargo test --offline --locked -p cg-indexer --lib overlay::covered_imports
cargo test --offline --locked -p cg-indexer --lib native_mobile::standalone
python3 verification/mobile20/run.py ../upstream target/debug/examples/mobile_inspect target/debug/codeweave raw.json
python3 verification/mobile20/controls.py /path/to/previous-dot61-codeweave target/debug/codeweave public.json
python3 verification/mobile20/mutate.py . target mutations.json
```

The previous [SCIP cohort](../scip19/README.md) is re-executed separately using its identical transport. For a produced TypeScript program, the archive controls compare the old version with a new sync of identical sources, an independently fresh index, and a collision/add/remove sequence. They verify the existing compiler IDs and edges separately from newly recovered source dependencies.

The specific [React Native 0.73.0 bridge source](https://github.com/facebook/react-native/blob/1eb4bf0d3af1fe267f5de6bf4bbe1e65d41fea1b/packages/react-native/React/Base/RCTBridge.mm#L75-L80) chooses explicit native module name or class name; [RCTUtils.m](https://github.com/facebook/react-native/blob/1eb4bf0d3af1fe267f5de6bf4bbe1e65d41fea1b/packages/react-native/React/Base/RCTUtils.m#L1030-L1039) then removes **one** RK or RCT prefix. A prefix-dependent static binding requires a matching exact registry dependency declaration. A plain name is independent of that additional version proof. On unknown versions, tentative owners still veto otherwise ambiguous bindings; npm aliases are not accepted as that package. A manifest is not proof of installation.

`sdk_source.py RCT_SOURCE_DIR TSC_SCRIPT OUT` verifies SHA-256 of three files from that exact Git commit, preprocesses the actual `RCT_EXPORT_MODULE` macro using `cc`, checks its separate Objective-C source rule, and invokes the locked [SCIP fixture](../scip19/README.md)'s TypeScript 6.0.3 compiler with `--noEmit --traceResolution`. It reads only the supplied files locally. The source check does not execute Objective-C's message dispatch. Unit tests cover the supported Android ReactPackage factory and actual event receiver chain separately from unrelated emitters, wrong namespaces and nontrivial factories; these too are source observations, not proof of delivery.
