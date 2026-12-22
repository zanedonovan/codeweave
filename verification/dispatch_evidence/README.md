# Deferred Flutter rebuilds and Java virtual targets

Two independent graph-completion rules. Both are bounded by source-file identity and defer to a compiler-owned (SCIP) document. A `calls` edge here means **possible indirect dispatch**, with `metadata.dispatch` explaining which kind. It is not proof of a synchronous/direct call or a runtime execution count.

* **Flutter:** an instance method of a direct SDK `State<T>` subclass calls bare `setState` (or `this.setState`) with a synchronous zero-argument closure. `T` must resolve to a direct, same-file SDK `StatefulWidget` subclass. The potential destination is the unique same-class instance `Widget build(BuildContext ...)`. The SDK marks an element dirty; a later frame *may* rebuild it. The source anchor is the call, not the beginning of the handler. See [Flutter State.setState](https://api.flutter.dev/flutter/widgets/State/setState.html). Conditional SDK imports, parts, unknown unqualified imports, mixins, shadowed methods and nested closures are not inferred. No Flutter SDK/device/frame execution was performed. Unrecognised callbacks and valid builds in other files can be missed.
* **Java:** for a parameterless `new Base() { ... }`, both the anonymous class's declared override and the same-file base abstract method must have published matching owner rows and a matching full supported signature. Direct abstract top-level classes and interfaces are considered, not external package guesses. Checks include exact argument/return types, visibility, source-resolved `@Override` or `@java.lang.Override`, nonstatic body, and duplicate anonymous rows. Scope is deliberately smaller than all legal Java: generic bounds, covariant returns, some custom types, complex constructors and checked throws are not resolved. A compiler can say more. The unmodified original Java input is also compiled and executed using an independent tiny caller: `new Splitter().make().separatorStart(2)` returns `3`. That specific runtime witness does not imply other indexer edges execute.
* **Non-example (Go):** the upstream gRPC positive places two different Go packages in one directory, without service-server registration, import/type identity, embedded stub or implemented service descriptor. A generated fallback's body never calls the application's override. We do not add a Go `calls` edge on the basis of overlapping method names.

## Reproduce

From repository root, with the original TypeScript project built at Git `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`, a frozen prior codeweave executable, Java with the `jdk.compiler` module, and a current Rust CLI:

```sh
cargo test --locked -p cg-indexer --test dispatch_evidence
cargo build --locked --bin codeweave
python3 verification/dispatch_evidence/observe.py ../original --baseline /path/to/c84f566/codeweave --binary target/debug/codeweave --out observed.json
python3 verification/dispatch_evidence/mutate.py --root . --target target --output mutations.json
```

The two local source fixtures are literal MIT-licensed inputs from the [pinned framework integration tests](https://github.com/cloudspannerecosystem/spannercg/blob/0be8aa41994daa80a3f2262bed4c6ff12dc4494b/__tests__/frameworks-integration.test.ts); the comparison checks input equality before running the three CLIs. Compare labelled edge kinds and both natural node ranges. Negative/ambiguous cases are source-indexed, not asserted to compile unless explicitly stated.
