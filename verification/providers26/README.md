# Source-declared providers, static values, and fixed prior cases

The fixed cohort is six whole groups from pinned `extraction.test.ts` at
`0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. The real TypeScript AST selector
binds 17 previously linked literal declaration/invocation IDs and 43
syntactic expectations. The accepted .68 ledger is 17/17 original and
10/17 native. No Phase 26 source site is a new denominator contribution.

Kotlin uses ordinary `src/commonMain` and sibling `src/jvmMain` or
`src/androidMain` source paths within one root, exact package, declared
expect/actual modifiers, compatible bounded signatures, unique graph
declarations, and explicit common import evidence. The direction is
a declaration candidate for impact, not a claim that Gradle configured
a target. Primitive shadow declarations, explicit competing imports,
unsupported signatures and ambiguous candidates abstain. A common import
never chooses an arbitrary platform actual. There is no inferred runtime
constructor.

The literal #5193 whole project fails real Kotlin compilation at the
unrelated `Platform().describe()` expression (the expected class has
no constructor). The asserted dependency is the separate explicit
`systemProp("os.name")` call. The actual source graph preserves that
declaration dependency; the compiler control removes only the invalid
return expression, then compiles and disassembles the call to
`demo.internal.SystemPropsKt.systemProp`. This is not a claim of
whole-literal compiler success. The literal #5272 also fails: ReentrantLock
has no `acquire` member. The corrected `lock()` declaration compiles,
but the external alias is not speculatively bound by the source resolver.
The #6224 fixture compiles with explicit common source inputs to the
Kotlin JVM compiler; no Android runtime or SDK build is claimed.

Java source evidence binds the direct return-value field access to both
the unique accessible static field and its owning class, using exact
declaration/site coordinates, declared package and import, project/source
set or same-directory scope, and lexical shadow/Unicode translation
guards. No instance read is reclassified as a call or type by capitalization.
Actual JavacTask Trees symbols witness static `JsonScope.EMPTY_DOCUMENT`
versus instance `Reader.helper`, and the counterfactual shadow selects
`Other.EMPTY_DOCUMENT` instead.

Go evidence is a directly observed `init` assignment of the concrete
literal to a package variable of an ordinary interface type; compare
the complete supported method set and receiver mode with unique
same-directory package declarations and a local go.mod marker. The
variable-to-concrete edge is a reference, with actual assignment path
and position in metadata. No hypothetical call to API.Marshal exists
in the original source. Extra writes, address escapes, unknown build
variants, imported signatures and mismatched or pointer-only methods
abstain. The real go/types probe verifies the literal variable's interface
assignment; it does not execute the project. All synthetic SCIP documents
in native tests are authority controls, not compiler artifacts.

The unsupported original #5272, #5819 (missing TS type import) and
#8764 (ambiguous Python import root) stay visible. This tranche tests
source-level declarations, not complete compiler semantics, nor general
whole-program type inference.

```sh
cargo test --locked --offline -p cg-indexer --test declared_receivers --test java_wiring --test kotlin_package_collision
python3 verification/providers26/replay.py ../upstream "$CLI" "$PORTABLE_BODY_PROBE" "$GRAPH_QUERY_PROBE" verification/quality/92cb6e3 /tmp/providers.json
python3 verification/providers26/controls.py ../upstream "$KOTLIN_HOME" "$OLD_CLI" "$CLI" /tmp/provider-controls.json
```

The compiler-only form (without OLD_CLI/CLI) runs actual Kotlin,
JavacTask and go/types on the fixed inert inputs. The optional
`CW26_PREFLIGHT=1` mode allows same-epoch developer checks, never accepted
as the final migration proof. The actual final migration requires a
new publication on unchanged bytes, repeat no-op and fresh/warm
equality, explicit invalidation and real public impact navigation.

The two `*-preflight.json` receipts record an interim developer build, not
the final immutable epoch. They retain the actual binary and driver digests.
`compiler.json` records the separately repeated compiler-only controls
against the current driver. The selected guard-mutation verifier replays the
three named native tests on the exact frozen source and read-only locked
dependency artifacts; compiling faults must trigger the expected assertion:

```sh
python3 verification/providers26/mutate.py . "$PRODUCT" target /tmp/providers-mutants.json
```

Final integrated product `3f9f53f32fdb5b25459c53a15b358e7c77ae38b3`
(derivation .69) reproduced all 17 literal original invocations. Native
assertions improved from **10/17 to 14/17** (5193, 5738, 6224, 8911;
no losses and no new original declaration contribution). Five compiler
controls and the actual same-input old→new publication, repeat no-op,
invalidations and restored fresh/warm query snapshots passed. Three
deliberate compiling provider-guard faults failed their unchanged named
assertions, after three unchanged baseline passes. This is selected
mutation evidence only. `attestation.json` binds source/tree, locked build,
executables and exact reports; the earlier 108-test grouped pre-epoch
run is distinctly labelled, not a substitute for independent full
candidate acceptance.
