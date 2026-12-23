# Constructed local receivers
The fixed cohort contains four previously linked static declarations in
`resolution.test.ts` at 1970, 1989, 2074, and 2115, expanded into 24 runtime
invocations (18 syntax-level expectation sites, 78 after expansion). The exact
pinned TypeScript AST selector and parent 32-case runner are reused; no P25
original declaration IDs are new. The accepted .67 ledger has 12/24 in this
cohort and 20/32 overall.

Two ordinary Lua prototypes and the Kotlin same-line body are genuine missing
source-grounded cases. The new Lua edges are possible declaration navigation
in the closed source profile, not a proof of runtime execution or host
environment. The test driver invokes system Lua 5.4 only with the identified
inert upstream source literals and authored modifications. Kotlin uses the
existing compiler JAR, no source execution; disassembly identifies the actual
declaration. Admission uses an original-byte-aligned whole-tree certificate,
never a generic correction. The new recovered receiver profile requires
immediately adjacent, stable niladic construction and a unique ordinary
top-level class/member; unsupported visibility, arity, extension, constructor
and binding shapes abstain. A bare source type guess is not compilation.

The literal C# private method remains compiler-invalid. Ruby, Dart, Swift,
Luau and R runtime/type controls outside this scope are not claimed. A Lua
negative that names a later-declared local from an earlier closure actually
raises a nil-method error; its missing graph edge is correct, not an asserted
runtime dispatch. The authority control is a deliberately synthetic SCIP
coverage-only document, not a claim about a Lua compiler.

```sh
cargo test --locked --offline -p cg-extract --test kotlin_member_recovery -p cg-indexer --test lua_table --test kotlin_package_collision --test workflow
cargo build --locked --offline -p spannercg --bin codeweave -p cg-core --features cg-core/verification-probes --example graph_query_probe
python3 verification/constructed25/replay.py ../upstream "$CLI" verification/quality/908999e/p17-es-full.json /tmp/receivers.json
python3 verification/constructed25/controls.py ../upstream "$OLD_CLI" "$CLI" "$GRAPH_QUERY_PROBE" "$KOTLIN_HOME" /tmp/controls.json
python3 verification/constructed25/mutate.py . 867334854214f0d98180d396c3936d841fb01d51 target /tmp/mutants.json
```

The controls require same-unchanged-input migration to publish once, then a
no-op, warm/fresh equality, exact source and target navigation with the Rust SDK
and public CLI, authority suppression and invalid-input rollback. The optional
`CW25_PREFLIGHT=1` mode allows same-epoch developer checks (not migration
evidence). Only three selected compiling faults are tested; the result is not
a whole-project mutation percentage.
