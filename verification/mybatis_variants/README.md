# MyBatis fragment selection and raw framework integration

**What the edge means.** A mapper statement or fragment may include another fragment. MyBatis selects SQL fragments using the current database ID. A MySQL-only statement cannot include a PostgreSQL-only fragment, even if it is the only one with that name in the repository. The native graph reports a source-level `references` relation, not a mapper registration or a query execution. A named source records its condition as `sourceDatabaseId` on the edge; no deployment value is inferred.

For a literal vendor, select its single exact variant or a single default when no exact variant exists. For a default source, link only if the family consists solely of a single default. In particular a default fragment nested under multiple callers does not inherit an arbitrary caller's vendor. Duplicate or dynamic selectors abstain, including another compiler-covered declaration. A vendor-only self-closing fragment really can override nonempty default SQL. Declarations written with their own namespace twice (source `namespace="demo.Ops"`, `id="demo.Ops.cols"`) occupy the same MyBatis key as a local `cols`, without rewriting either indexed declaration ID.

Only scanned, competent mapper XML in the same project/source-set contributes candidates. There is no assertion about ignored files, runtime variables, external artifacts, database configuration or unmodeled names. Literal selector names are limited to 96 ASCII letters, digits, dot, underscore or hyphen; a selector outside this profile stays unknown. No SQL body or dynamic provider expression is needed for the graph metadata.

[MyBatis 3.5.19 fragment selection](https://github.com/mybatis/mybatis-3/blob/mybatis-3.5.19/src/main/java/org/apache/ibatis/builder/xml/XMLMapperBuilder.java#L278-L307) and [namespace application](https://github.com/mybatis/mybatis-3/blob/mybatis-3.5.19/src/main/java/org/apache/ibatis/builder/MapperBuilderAssistant.java#L80-L98) are the library contracts tested here. `MapperProbe.java` uses that release's bundled DTD, `XMLMapperBuilder` and `getBoundSql` with synthetic inputs. It does not open a data source, execute a query or start a service.

## Reproduce

Use the pinned upstream tree at `0be8aa4` with dependencies installed, an epoch .66 CLI for the previous product and the current frozen CLI for the candidate. `compiler.py` checks the official `org.mybatis:mybatis:3.5.19` JAR SHA-256 before use. `public.py` runs the historical executable with isolated LLVM profiling; `--stage` cannot attest an epoch upgrade.

```sh
python3 verification/mybatis_variants/compiler.py "$MYBATIS_JAR" compiler.json
python3 verification/mybatis_variants/run.py "$UPSTREAM" "$CODEWEAVE" raw.json
python3 verification/mybatis_variants/public.py "$OLD_CODEWEAVE" "$CODEWEAVE" public.json
cargo test --locked --offline -p cg-indexer --test java_wiring
python3 verification/mybatis_variants/mutate.py "$PWD" "$PWD/target" mutants.json
```

All 19 selected bodies in `frameworks-integration.test.ts` previously had weaker edge projections. Here the original assertions (96 static sites) are evaluated without translating graph IDs, relation kinds, qualified names or entity types. The four other declarations in that suite were already measured and are excluded. The literal iBatis 2 fixture is not a MyBatis 3 SDK test. Do not equate mismatching framework expectations, no-assert bodies, or JVM compilation with proof of deployed behavior. This verification does not alter the existing Spring release gate.

## Literal outcomes on epoch .66

The unchanged reference passes 19/19. The previous native CLI passes 13/19. Six bodies fail: #327 (full bean/implementation chain), #475 (iBatis 2 local include), #539/#637 (Spring config binding predicates), #713 (standalone concrete field receiver), and #948 (unsupported direct Go stub→keeper calls). These are declaration-level outcomes, not six proven product bugs. The vendor-only fragment mismatch is a separate, independently reproduced failure; the upstream MyBatis #408 fixture only has a default fragment.
