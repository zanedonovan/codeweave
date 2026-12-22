# Which reference behavior is tested?

This ledger measures **behavior on pinned original examples**, not Rust line coverage. A Rust unit test can execute a line without checking what SpannerCG returns; equally, passing an original Vitest suite on the original engine alone says nothing about the port.

## Inventory on the 20be570 snapshot

[Machine-readable inventory](vitest-inventory-phase4.json) • [original source surface](upstream-surface.json) • [local CLI, MCP, language and synthesis contracts](20be570/contracts.json) • [snapshot and actual binary](20be570/manifest.json).

| Evidence | What it establishes |
|---|---|
| 227 original Vitest files; 2,915 static test declarations | Source denominator, **not** 2,915 runtime tests. Parameterized, generated and gated declarations are not expanded. |
| 373 declarations in 40 files linked to a paired observation | At least one identified projection of the original input was tested in both engines. **Not 373 fully ported original tests.** 2,542 declarations have no identifiable pair in this ledger. |
| 81 original project scenarios: 45 synthesizers, 22 framework, 14 app/native | Both CLI programs are run and natural declaration endpoints + relationship kinds compared. 34 scenarios include all measured positives, 24 miss at least one, one port index fails and 22 have no positive witness. Empty sets are not proof of correct abstention. |
| 260 original extractor invocations linked to 258 declarations | 242 matched the normalized graph projection; 18 parsing differences are explicitly recorded. Separate C intermediate-record and specialist grammar checks overlap these sets. |
| 69 original Vitest cases ran on original Node | Baseline validation only. Not counted as paired cases simply for passing. |

Much is not covered. The original extraction suite alone has 606 declaration sites: 263 linked, 343 without a paired observation. The original resolution suite has 156, framework definitions 113, target installers 105 and upgrades 50; **none of these sites** have an attributed pair in this snapshot. Selected equivalent Rust tests do exist elsewhere. No equivalence conclusion in either direction follows solely from a filename, an identical flag, a symbol count, a zero-positive case or a coverage percentage.

The 48-file independent polyglot corpus, real compiler-produced SCIP files, nine MCP tools, concurrent reader/writer, source retention, HTTP/stdio and mutation probes are complementary. They do not automatically satisfy an original assertion. Likewise three source-adjudicated reference edges are not counted as matches: see [paired original/repaired cases](20be570/adjudicated.json) and the raw reference reports.

## Complete CLI assertion replays

In a separate [paired replay on the public f8a0bbf snapshot](public-repo/f8a0bbf-cli-predicates.json), the original passed **8/8** and Rust **2/8**. We transcribed every output/exit assertion and used the exact file literals from all five `cli-node-command`, both `cli-query-command` and the one `cli-affected-paths` cases. Only the mechanism for selecting the local indexed repo is translated. Indexing uses each public CLI's defaults; no output normalization hides actual CLI format differences. An argument diagnostic and human search with no misleading score percentages pass. Source/fence/location formatting, the raw-score JSON array and absolute affected paths differ. Missing text is not a request to enable private-source retention by default. Run `python3 verification/quality/cli_assertions.py /path/to/reference /path/to/codeweave --out /tmp/cli.json`; strict exit is nonzero for a disagreement. These cases are separate from the 373-site historical projection above.

See also [public-project E2E and source-adjudicated red controls](public-repo/README.md).

## Explicit contract boundary

| Surface | Required behavior vs intentional exclusion |
|---|---|
| Local indexing, sync, live watcher, revisions, daemon, search/impact/explore, MCP, rollout and consumer plugins | In scope when a local user can observe it. Require a concrete positive and a failure/negative control. A different SQLite storage layout or a real SDK is not an excuse for missing behavior. |
| Multiple repos/team access, stored source and credentials | Local project/revision identity, isolation, cross-repository edges and remote reading are in scope. A shared SQLite file is **not** an equivalent of multi-tenant Cloud IAM. |
| Google Cloud Spanner schemas, emulator, provisioning, registry database and IAM | Deliberately absent in a provider-independent Rust/SQLite port. No GCP account or credential is needed. Their locally meaningful operations (e.g. listing authorized repositories, no unintended cross-repo reads) still need coverage. |
| TypeScript import/package API | An npm module API is not the Rust program's ABI. Public CLI/MCP semantics and language-independent graph/reference contracts remain in scope. |
| Runtime/framework proof | A source-supported candidate is not an executed application. Keep natural edge identities, ranges, provenance and explicit counterexamples. Source-invalid or undecidable outputs must remain visible separately from raw byte/reference agreement. |

Priorities: run more original CLI text/JSON/error assertions against both engines; port original resolution, native/framework and incremental invalidation cases; test installers and historical DB upgrades on supported operating systems. New projected measurements must record source SHA, executable SHA, inputs, true missing/extra records and abstentions. Measure coverage of handwritten Rust and of the derived kernel **separately**.

Reproduce the inventory with the original npm dependencies installed:
```sh
python3 verification/quality/behavior_inventory.py /path/to/clean-pinned-reference \
  verification/quality/20be570 --out /tmp/behavior.json
```
