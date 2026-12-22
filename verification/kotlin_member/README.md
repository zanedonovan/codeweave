# Kotlin: one specific implicit terminator, not general syntax recovery

Upstream fixture: `__tests__/frameworks-integration.test.ts`, “disambiguates a class-name collision across packages,” at revision `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. Both versions of `class Bar { fun who() = "alpha" }` in that four-file test are valid Kotlin; the pinned grammar nevertheless reports a hidden missing automatic semicolon at the class-body end. Ignoring every parse error, or merely returning the best-looking class by name, is not a fix. In particular `CallerB.kt` imports the **beta** class, not the identically named alpha class.

The upstream CLI emits both `CallerB.b → alpha.Bar` (instantiates) and `CallerB.b → alpha.Bar::who` (calls). These two original targets disagree with the written import. The source-correct port instead links both to beta; they are two documented disagreements, not strict upstream matches or a blanket waiver of other discrepancies.

**Certificate.** For a one-line body with exactly one clean, expression-bodied method, replace one existing ASCII space/tab before `}` **in a temporary parse buffer only**. All erroneous subtrees must fit this exact shape. The entire control file must parse without errors, with the original visible node kinds, byte spans, parent-child/sibling relationships and named fields unchanged. Tree budgets and a maximum of 32 repaired sites apply. Extraction and JVM resolution both independently require the certificate. No source on disk is rewritten. Graph facts retain original coordinates and a partial-recovery diagnostic (1-based line and 0-based UTF-16 column; no source text).

Intentionally unsupported: no spare byte, trailing comments inside the body gap, block-bodied methods, properties, mixed malformed syntax, an additional erroneous package header, other unsupported Kotlin errors or a file requiring both SAM and terminal-member recovery. The resolver remains source-bound; no compiler classpath or broad runtime dispatch claim.

```sh
cargo test --locked --offline -p cg-extract --test kotlin_member_recovery --test kotlin_sam_recovery
cargo test --locked --offline -p cg-indexer --test kotlin_package_collision
python3 verification/kotlin_member/mutate.py --target target --output /tmp/kotlin-mutations.json
```

The mutation harness runs three selected certificate faults against an isolated copy of the exact native guard using the pinned parser, and a fourth JVM consumer fault against the actual indexer graph tests. A build error is not a kill. The separate corpus test is needed: admitting a file is not proof that the right class was linked.
