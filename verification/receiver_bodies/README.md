# Declared receiver checks

Upstream is pinned at `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. Four complete, unchanged resolution suites contain nine distinct original test declaration sites and 29 runtime invocations. Three loop declarations expand into 17, four and two literal table rows; the report records their source positions, ids and complete runtime titles. The two lanes use the same test file, pinned bytes, Vitest framework and unaltered expectations. The adapter only projects actual public query results or stored facts. A positive upstream result does not establish a legal or dynamically executed call.

The finite Go feature recognizes addressable variables: direct nominal parameters, method receivers and simple named variables initialized with an empty struct literal. It understands one explicitly named local field (including a pointer field) and simple calls with zero or checked string arguments. All type paths and the method must belong to this file and package, be unique in the indexed package census and not compiler-owned. Anonymous/embedded/generic owner types, deep selectors, complicated function scopes, platform-conditional files and imports with unknown default package name are deliberately not inferred. A method declared on a pointer cannot be called on a nonaddressable named-factory value; uncertain promotion from an embedded pointer is withheld. None of these proofs are general `go/types` inside the shipped binary.

`compiler.py` separately parses, type-checks and inspects the original Go #2610/2683 sources plus synthetic regressions. It compares local targets/sites of the indexed graph against Go `types.Info.Selections`, and confirms the real external `database/sql.DB` and `net/http.Handler` selections were not redirected to local methods. It compares both the native CLI and public `cg_core::LocalGraph` SDK via graph_query_probe. A private C# method called by another class is a genuine CS0122 compiler rejection; an explicitly public correction compiles and is reported separately, not silently counted as recovered C# navigation. Fixture code is not executed.

```sh
python3 verification/receiver_bodies/run.py ../upstream target/debug/codeweave /tmp/paired.json
cargo test --locked -p cg-indexer --test factories
cargo build --locked -p cg-core --features verification-probes --example graph_query_probe
python3 verification/receiver_bodies/compiler.py ../upstream "$(command -v go)" /path/to/isolated/dotnet8 target/debug/codeweave target/debug/examples/graph_query_probe /tmp/observed.json
```

**Measured:** original 29/29; native 2/29 before and 6/29 after (+4, all measured Go cases). The previous Pascal local and Python nested-scope controls remain green. There are 38 distinct static expect expressions and 98 appearances when summed across the runtime rows, not 98 proven independent semantics. Other-language misses remain visible in the report, including one Kotlin parse refusal. [Before](before.json), [after](after.json), [compiler and public SDK/CLI](compiler-after.json). The separate public-C# correction compiles but still has no native call edge.
