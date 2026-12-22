# C# declared type slots

Source change `a001727`: C# 12 source declarations only. A matching `references` edge is not a constructor call, dependency injection registration, actual service implementation, or an observation of runtime code.

- [Complete 14 existing integration tests](resolution-after.json): original **14/14**, port **14/14** (previously [12/14](../java_fields/resolution-owner.json)). Only #1430 and #1483 are new successes in this cohort.
- [Complete C# record suite, baseline](records-before.json) and [after](records-after.json): original **2/2** on both. Port **1/2 → 2/2**; raw record extraction already worked. The second body exercises actual CLI indexing and the public native SDK file-dependent query. The two unchanged test declarations add three static assertions. A reverse dependency does not establish that a constructor ran.
- [Owner compiler/public-archive run](compiler-after.json): **10/10 selected controls**. On the literal C# 12 primary constructor the separate unresolved attribute generates two CS0246 diagnostics and Roslyn refuses to emit a library. The two constructor parameter *types* still bind, as do the other seven field/property/method type occurrences. Adding an inert attribute allows compilation. Both public traversal directions agree on all nine source/target identities and UTF-16 signature coordinates. The verifier compiles fixture input only to an in-memory stream; it never loads or runs the resulting fixture code. Its *own* trusted Roslyn probe is executed.
- Control cases include valid qualified, generic-parameter and alias bindings outside the current profile (deliberate omissions, not recovered relationships), arity mismatch CS0308, separate global alias conflict CS0576, record/closed generic type slots and restoration. Native tests cover project-marker-only changes, compiler-owned endpoints, duplicate/partial/hidden types, preprocessor and same-file decoys.
- This is not a Roslyn replacement. Admitted targets are top-level public classes/structs/interfaces/enums/records in the same declared namespace and unambiguous bounded source scope. Nested types, alias-qualified names, partial declarations, type-parameter shadows, project classpaths, MSBuild compile-item and conditional evaluation are not inferred. With no project marker, both files must share a directory.

## Reproduce

From the Rust workspace with locked dependencies, the pinned upstream tree (including its original tools) and a local .NET 8 SDK:

```sh
cargo test --locked -p cg-indexer --test mediatr
cargo build --locked -p spannercg --bin codeweave
cargo build --locked -p cg-core --example graph_query_probe --features verification-probes
cargo build --locked -p cg-extract --example portable_body_probe
python3 verification/framework_route_bodies/resolution.py ../upstream target/debug/codeweave /tmp/integration.json
python3 verification/csharp_type_slots/records.py --upstream ../upstream --binary target/debug/codeweave \
  --probe target/debug/examples/graph_query_probe --extract target/debug/examples/portable_body_probe --strict --out /tmp/records.json
python3 verification/csharp_type_slots/compiler.py "$DOTNET_ROOT" target/debug/codeweave /tmp/roslyn.json
```

The owner used Linux x64 Microsoft .NET SDK **8.0.428**, Roslyn **4.11.0-3.25569.22**, .NETCore runtime/reference pack **8.0.34**. The official SDK archive was verified against the SHA-512 from [Microsoft's 8.0 release metadata](https://dotnetcli.blob.core.windows.net/dotnet/release-metadata/8.0/releases.json) before extracting just the host, base runtime, net8 reference pack and compiler, 158 MiB. No global installation or runtime dependency for Codeweave, no NuGet feed, no user workload or telemetry needed. The compiler runner and its typed probe hashes and the CLI/probe binary hashes are included in receipts; owner ELF is an integration working build, not a release artifact.
