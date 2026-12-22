# React Native / Expo: source-bound mobile navigation

These are **static links**, not proof of an installed native package, a successful build or an actual runtime dispatch. Source: seven byte-identical [pinned upstream project](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b) test inputs (Apache-2.0), identified by suite, test title and per-file SHA-256 in `observed.json`. Three controls add missing declarations explicitly. They do not prove full language or framework parity.

**What appears in the graph:**

- An actual `expo-modules-core` import, unchanged receiver, literal module lookup and method call can link to Swift or Kotlin `Module.definition` registrations. The native declaration needs source imports, one literal `Name`, one literal `Function`/`AsyncFunction`, and an implementation block. A property isn’t a function. [Expo module API](https://docs.expo.dev/modules/module-api/).
- JS `NativeModules.Name.method()` or a top-level constant holding that module can link to a public Java `@ReactMethod` on an imported RN base class with literal `getName()`, or an iOS `RCT_EXPORT_METHOD`/`RCT_REMAP_METHOD` inside an explicitly exported module with the canonical bridge header. For iOS last-step macro handling, the bounded scanner does not execute a preprocessor. [Android module contract](https://reactnative.dev/docs/legacy/native-modules-android), [iOS module contract](https://reactnative.dev/docs/legacy/native-modules-ios).
- If **two platforms** expose the same registered module and method, the graph contains two directional `platform_alternative` relations; these do **not** enter the call graph. A JS call may have one destination per platform. This does not imply both will execute or that one platform calls the other.
- An imported JSX component backed by default-exported `codegenNativeComponent` generates a `calls` edge **tagged `jsx-render`**, matching upstream’s *logical render* relation. It does not mean JavaScript invokes the native implementation directly. An explicit `codegenConfig.ios.componentProvider` map and a uniquely matching `RCTViewComponentView` interface and implementation yield a separate `implements_native_view` edge to the native class. [Fabric component contract](https://reactnative.dev/docs/fabric-native-components-introduction).
- Candidate identities are keyed by nearest package manifest, framework, platform, module and method. Duplicate module registrations on one platform suppress that platform, even if they define different methods. A covered duplicate still vetoes uniqueness: compiler ownership cannot make another candidate unambiguous. Overlays with exact-text SCIP documents supersede these heuristic additions.

**Where this intentionally differs.** Original built-in tests report three cross-language event-handler edges from strings with no proven receiver pair (one uses an unbound JS emitter, another an unknown Objective-C singleton and a listener parameter). We do not implement event-channel synthesis in this slice. An unregistered UIView with a similar name is not a Fabric implementation. SDK-incomplete inputs and iOS↔Android `calls` are not copied as facts. Dynamic names, false imports, recovered JS/TS ASTs and ambiguous cases fail closed. Scope marks a *package*, not its runtime loader. Nested workspace package references, Swift/Kotlin typealiases or gradle variants, TurboModule autolinking, transitive headers or split Fabric declaration/implementation files, Android Fabric bindings, side-effecting monkey patches, and full target/runtime/compiler semantics are not covered. The static JS veto is intentionally file-wide and may abstain for disjoint scopes sharing a local name. Supported imports are direct static value imports; this is not a complete Metro resolver.

## Reproduce

From the repository root, with the original's pinned checkout and its TypeScript CLI built and pinned binaries supplied:

```sh
cargo test --locked -p cg-indexer --test native_mobile
cargo build --locked --bin codeweave
python3 verification/native_mobile/observe.py ../original --baseline /path/to/f8a0bbf/codeweave --binary target/debug/codeweave --out observed.json
python3 verification/native_mobile/mutate.py --root . --target target --output mutations.json
```

The comparison launches three public index CLIs over the same files, with temporary HOME/DBs, no daemon, no source upload and no app execution. Exact natural endpoints include file, kind, name and line range, plus edge type. Inspect `observed.json` for raw evidence (including deliberate disagreements); integration tests separately assert metadata, compiler precedence, source spans, typed callers/callees and warm-index deletion/rebinding. Mutation evidence is scoped to the listed guards; it is not overall coverage or an independent precision estimate.
