# Local receiver declaration audit

This tranche repeats exactly the existing 32 upstream receiver/disambiguation runtime invocations (12 distinct test declarations). It adds zero upstream sites. Keep the 11/32 phase-17 receipt in `verification/local_es_calls/after.json`. The two C++ same-name cases and unsupported languages remain visible. In particular, Roslyn rejects the unchanged default-private C# call; the corrected `public` case is not an upstream pass.

Run on the same rebuilt CLI and SDK probe:

```sh
cargo build --offline --locked -p spannercg --bin codeweave
cargo build --offline --locked -p cg-core --features verification-probes --example graph_query_probe
python3 -B verification/local_es_calls/paired.py "$UPSTREAM" target/debug/codeweave /tmp/paired.json
python3 -B verification/local_nominal_receivers/check.py "$UPSTREAM" "$LOCAL_DOTNET8" target/debug/codeweave target/debug/examples/graph_query_probe /tmp/compilers.json
cargo test --locked --offline -p cg-indexer --test nominal_chains --test rust_modules --test factories --test java_factory
```

The Python source observer compiles (never executes) code and inspects symbol tables and bytecode. This proves local storage/method *lookup*, not that CPython selected one implementation. The SQLite graph therefore labels the source-owned Python method `possible-virtual`; explicit attribute replacement, decorators and rebinding are negative controls. The Rust observer checks the compiler's MIR for the declared nominal reference and checks a trait-only dispatch separately. Roslyn obtains the actual C# invocation symbol and accessibility diagnostics; Java uses javac and disassembles compiled methods with javap without loading a fixture as application code. Each positive or negative also checks both SQLite-backed public CLI and SDK navigation, including reverse direction on a hit. Identically named files or methods are not interchangeable.

Scope is deliberately small: straight-line local/parameter binding, an ordinary class/struct, checked niladic member, actual same-unit source declaration and raw call coordinates. No general type checking or runtime collection is added to Codeweave. Imported/complex Rust bindings, custom Java constructors, Python metaclasses and virtual dispatch outside the observed source are not verified. The optional CLI observation runner needs Java and Rust toolchains and an externally supplied authenticated .NET 8 SDK only for verification; the shipped binary has no such runtime dependencies.

Owner receipts: 32/32 reference, 15/32 native (11/32 on .59, four true gains: Python, Rust literal, Rust typed borrows, package-private Java). 19/19 separate compiler/source/SQL-backed checks. Test binaries: 10 local nominal, eight factory, 15 Cargo-identity, four Java; 37/37. These are bounded developer checks, not combined release coverage or an exhaustive call graph.

Three isolated compilable faults on the frozen receiver source were killed by ordinary assertions: dropping Python's public uncertainty qualifier, skipping Rust's struct-initializer check, and accepting C# implicit-typing despite an explicit competing `var` type. Baseline 10/10; maximum private disk allocation measured after linking: 233,644,032 bytes. This is a targeted mutation check, not a whole-program score. See `mutate.py` and `mutations.json`.
