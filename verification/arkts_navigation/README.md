# Scoped OHPM and ArkUI source navigation

Product: `3f9f53f` (epoch .69), reviewed language source checkpoint `09ca942`. Fixed reference: `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. This is a fixed **existing** comparison cohort, not a denominator increase.

| Unchanged original suite | .68 | .69 |
|---|---:|---:|
| ArkTS Extraction (16 bodies) | 16/16 | 16/16 |
| ArkTS resolution (7 bodies) | 2/7 | 5/7 |
| Total (69 direct static assertion sites) | 18/23 | 21/23 |

All 23 original bodies actually pass on the unmodified upstream implementation. The native result improved at exactly `arkts-resolution.test.ts:115`, `:245` and `:378`, with no old pass lost. The original source and verifier fingerprints are identical between the two native runs: `observed/baseline.json` and `observed/final.json`.

## Source evidence and boundaries

- A real OHPM source package now identifies its explicit local `file:` dependency via its nearest confined `oh-package.json5`. The admitted declaration's own manifest name, main path and actual ES export/re-export chain determine the target. An exact declared private field, compatible initialized class type and plain instance method give a **possible static target**, not observed runtime dispatch. The ordinary `.ts` consumer can reach the same `.ets` type. Config-only edit/removal and bad/duplicate or redirected authorities cannot fall through to a same-name package. No package install, remote path, implicit default entry, or globally guessed suffix is used.
- The manifest parser supports a bounded data-only JSON5 subset (simple unique quoted/unquoted keys; unescaped quoted strings; ordinary scalar/object/array values; comments; trailing commas). It is not a general JSON5 interpreter. Unsafe paths, computed fields, JS array elisions, escapes in authority names, executable forms and ambiguous sources abstain. Directory descriptors and the named regular-file identity are validated on Unix; on platforms without this confined loader a present OHPM scope abstains. No Windows OHPM verification or full Harmony compiler integration is claimed.
- The named ArkUI emitter reference requires an exact default SDK import, a named static readonly literal numeric declaration, an exact source-local event ID constructor and direct local registration/publication sites. Its relation is `possible_event_subscription`, not an imperative call to the subscription, an observed callback or delivery. Unknown additional direct provider uses, aliased/escaped provider or constant identity, writes, same-value different constants, dynamic callback shapes and ambiguous source locations make the narrow profile abstain. Unsupported declaration wrappers/decorators, complex field receivers, constructor/dispatch variants or unknown framework scopes are not comprehensively modeled. Same-line colliding raw method IDs cannot supply a new source target.
- Two original cases remain red: `:184` assumes the assigning method triggers a build for state not established to be observed by that build, and `:330` lacks the actual registered route manifest. No invented runtime rerender, page registration or successful navigation was added solely to satisfy those assertions.

## Actual independent source controls

The frozen .69 CLI and SQLite observations verify 16 cold/warm/fresh snapshots; config-only dependency switches and removal; poisoned nearest/duplicate manifests and symlinks; source ambiguity, wrong arity, private target, type-only and reassigned receiver boundaries; three separate source/target/barrel SCIP abstentions; and the source-free selected profile refusing OHPM policy replay. Fifteen named-emitter inputs produce exactly one possible relation on the supported initial and restored fixtures, with none on the negative cases. The TS 5.9.3 check uses the exact authored nominal source bytes with an explicit equivalent path mapping and `.ts` extension to verify the compiler-selected type and method: it does not pretend TypeScript ran OHPM or Harmony. The old .68 executable independently ran the same corpus. Neither source text nor unrelated manifest values are persisted merely for this analysis.

The exact grouped indexer tests passed 108/108 across its library, ESM, declared receivers, Java local/wiring, Kotlin/package and RTK suites. Three selected independently compiled manifest-parser faults (duplicate-key overwrite, parent main traversal, JS elision) fail distinct actual tests against the identical locked TypeScript grammar. The mutation pass samples the real manifest-parser source; it is not a mutation rate for the entire OHPM filesystem policy or ArkUI event graph.

## Replay

From the repository root, set `UP` to a clean checkout of the exact reference with its pinned Node dependencies, `OLD` to the immutable .68 Codeweave CLI, `OLD_SOURCE`/ `OLD_GRAPH` to its actual c_family_probe/graph_query_probe, and `CLI`/`SOURCE`/`GRAPH` to the matching candidate executables. Use a disposable `OUT` directory. These scripts run only the declared original assertions and inert authored fixture source, never the applications or external package scripts.

```sh
python verification/arkts_navigation/run.py "$UP" "$OLD" "$OLD_SOURCE" "$OLD_GRAPH" "$OUT/baseline.json" --legacy
python verification/arkts_navigation/run.py "$UP" "$CLI" "$SOURCE" "$GRAPH" "$OUT/final.json"
python verification/arkts_navigation/controls.py "$UP" "$OLD" "$OUT/old-controls.json" --legacy
python verification/arkts_navigation/controls.py "$UP" "$CLI" "$OUT/controls.json"
python verification/arkts_navigation/mutate.py "$OUT/mutants.json"
```

Receipts in `observed/` identify the actual binary, probes, source/test digests and verifier fingerprints. They do not contribute additional paired declarations or an inferred token-saving score.
