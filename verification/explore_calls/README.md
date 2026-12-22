# Who might depend on this symbol?

On the pinned seven-file [original fixture](original-observed.json), the actual typed reader finds:

| Search | Incoming materialized call | Static evidence in a test-like file |
|---|---|---|
| `target` | `feature.ts::caller`, `feature.test.ts::checkTarget` | Direct: `checkTarget → target` |
| `deepHelper` | `mid.ts::midCaller` | Two calls: `mid.test.ts::checkMid → mid.ts::midCaller → util.ts::deepHelper` |
| `untestedHelper` | `untestedCaller` | None observed within three caller hops in the selected snapshot; **not** “untested” |
| `lonelyLeaf` | None | No blast entry |

Each witness in [the public receipt](public-observed.json) includes the exact directed IDs, caller's indexed file, site line/column and provenance. All queries ran through the real CLI and an initialized SDK stdio service. Even without retained source the same call sites were available; no live source read or source snippet in this section. References, imports, virtual alternatives, locationless edges, and other repositories do not create evidence. Names classify already-reached files only: a convention such as `tests/` may miss unconventional tests or include a helper; **nothing here measures test execution or coverage**. Legacy archives without a qualification record from that exact published revision omit heuristic call sites; writer open or publishing another repository does not qualify them. Look at `heuristicSitesQualified`.

Only retained callable search hits are roots (up to four). The results distinguish truncated walks from complete bounded observations, even if an individual root is not represented. There are at most 32 adjacency queries, 72 consumed physical rows, 12 per expansion and one lookahead per query. Rows with oversize identifiers, names or paths are dropped with a truncation flag instead of aliasing two distinct nodes. When the complete escaped JSON would exceed its existing byte ceiling, whole witness groups are removed before any source body. The separate `impact` and `affected` operations have different evidence and traversal rules.

## Original behavior versus protocol output

All six byte-identical Vitest bodies passed on the pinned original. Native raw: blast **1/4**, and that pass only tests absence of a particular Markdown bullet; corroboration ranking **0/2** (the assertions parse bold Markdown source headers). No failed or vacuous Markdown assertion is relabeled as semantic proof. The independent typed reader returned the exact call chains above and genuinely included backend source in both ranking cases. For `item service` the 31-file fixture included `api/item/service.ts` alongside frontend snippets; for `DataService read load` that backend file led. This is measured existing behavior, **not** a new ranking algorithm, a real-world recall benchmark, or full parity.

## Reproduce

```sh
cargo build --locked -p spannercg --bin codeweave
cargo test --locked -p cg-core --test explore_budget
python3 -B verification/explore_calls/original.py ../upstream target/debug/codeweave /tmp/cw-new-cases
python3 -B verification/explore_calls/public.py target/debug/codeweave /tmp/cw-new-cases /tmp/cw-observations.json
```

The first verifier requires a clean built upstream at `0be8aa41994daa80a3f2262bed4c6ff12dc4494b` and a new output directory. It captures the actual original fixture files during indexing. The second runs the same native binary on them and independently checks the witness paths and positions against both indexed call rows and fixture lines. Its 55 checks include strict protocol shape and unavailable checkout authority; those are not 55 original tests. No network, user profiles, credential access, hosted builds, model calls, or token measurements in these evaluations.

[Four compiled fault injections](mutations-observed.json) against immutable product `cf89cca` were each caught by the selected native integration test after a clean eight-test baseline. This is a focused guard check, not a whole-product mutation score. Re-run: `python3 -B verification/explore_calls/mutate.py . cf89cca /tmp/cw-mutations.json`.
