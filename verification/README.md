# Independent verification: Rust code graph vs pinned SpannerCG

**Scope:** an offline-capable native indexer, one or more local repositories, SQLite publishing and read-only MCP. This is a working subset with measured behavior differences, not a feature-complete drop-in, Google-operated service, or validated token-saving percentage. The upstream codebase is MIT; the independent comparison used [0be8aa41](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b), unmodified. No private code or credentials were used.

## Proposal, acceptance contract and results

| Requirement / scenario | Verified by | Boundary |
|---|---|---|
| A local developer publishes once; a second agent can query without the original source tree or compiler installed | Real stdio initialization, real bearer-authenticated loopback HTTP and real stdio→HTTP adapter; both checkouts renamed before source lookup | Only explicit `--store-source` produces retained source excerpts. Metadata/signatures can still be sensitive. |
| Wrapper runs the existing 20 native Rust/tree-sitter extractors without a Node, Google or Spanner runtime | 41 input files, all 20 language IDs, compared with upstream's live JS/WASM extraction oracle in `cg-extract`. Independently compared the four repacked generated C parsers byte-for-byte to pinned `parser.c` sources. | Tests compare normalized raw graph fields. Port separately canonicalizes duplicate raw identities, e.g. Dart double-walk and R same-line declarations. Raw extraction does not establish linked/query parity. C toolchain needed to build grammars. |
| Sources and all reported repo revisions agree within one graph read while publishing new generations | 4 independent HTTP readers made 96 requests during 24 alternating CLI publications. Both revisions observed; wrong symbol/source/revision combinations: **0**. Additional two-file-connection deterministic SQLite test holds read A across writer B. | The graph **publication** is atomic, not an ordinary mutable source working tree. Index an immutable checkout when reproducible input matters. |
| Exact cross-repository links don't degrade to matching a bare name | Two compiler-generated TS indexes, independently emitted by Sourcegraph `scip-typescript@0.6.2`, two local npm packages with identically named `index.ts`: links in both directions. Passing function as a value is a reference, not a call. Adding a third repo declaring the same package/version/symbol suppresses ambiguous resolution. Independently generated rust-analyzer fixture in cg-indexer. | Not a general SCIP import guarantee. Without embedded source text, first-import stale SCIP cannot always be detected; generate indexes from the same commit. Counts of recorded site candidates are not counts of successfully resolved targets. |
| Changed/removed files and tests become visible after sync | `affected billing.py` found `test_billing.py`; delete+sync removed it. Corpus checks covered ignored paths, oversized files, source retention, invalid/partial SCIP rollback, repository identity and stale/ambiguous targets. | Tests are candidates from static reachability and a filename heuristic, not evidence that they execute the changed behavior. Cross-repo test planning isn't implemented. |
| Keep reads within a trust boundary | No remote writer; actual unauthenticated request got 401; disabled tools rejected; dashboard and separate database isolation checked by CLI suites. | One endpoint + bearer + database is **one trust domain**, not repository-level ACL. Tool visibility is not an ACL. Anyone with that token can access hosted graph data through allowed tools. Use different DBs/processes/tokens for mutually untrusted groups. Endpoint binds loopback and does not terminate TLS; use SSH or an authenticated TLS reverse proxy for remote use. No Google IAM/enterprise sign-on. |
| Clearly separate equal symbols from unequal graph resolution | Matched end-to-end runs below, including real source, negative controls and manually inspected missing edges | No production scale, OS matrix, Elasticsearch, latency, agent-tool token or cost run. |

**Read-only review log:** Examined extraction/decode + native adapter and grammar integrity; graph storage, schema, revision transactions, FTS identity and graph walk/capping; corpus walker/cache, SCIP loader/overlay, resolution and publication guard; CLI/MCP routing/validation, adapter/token handling and dashboard. Returned findings to each owning developer. Retested fixes for duplicate ID abort in Dart, fair selection when one caller has many sites, partial SCIP coverage loss, misleading truncation/limits and bounded project config reads. The cross-repo and live-reader tests went through the executable, not an in-memory RPC mock. This is a targeted engineering review, not a security certification or formal proof.

## Measured differential

Same 50 input/configuration files on both sides: 38 upstream `kernel-parity` examples + 4 real upstream production sources + 8 small handwritten positive/negative/ignore files. After ignoring one source and ignoring the non-source `.gitignore`, **both indexed 48 files**. Test fixture programs themselves are never run. Input hashes: [manifest](corpus-manifest.json).

| Distinct natural identities* | Shared | Original only | Rust only |
|---|---:|---:|---:|
| Files | 48 | 0 | 0 |
| Symbol spans | 1,293 | 0 | 0 |
| All edge sites | 1,571 | 246 | 20 |
| `contains` | 1,265 | 0 | 0 |
| `calls` | 63 | 99 | 1 |
| `imports` | 9 | 39 | 0 |
| `references` | 197 | 50 | 2 |

\* Nodes: (file path, kind, name, start line, end line); edges: (source node, edge kind, target node, 1-based line or 0). This does **not** compare opaque IDs, columns, documents, revision bytes, code snippets, search rankings, multiplicity, or every graph fact. Raw counts differ: original 1,293 node rows / 1,826 edges, port 1,295 / 1,596. The line-only node identity merges two valid Rust rows that differ at finer granularity. Exact per-kind results, counts, digests and disagreement samples: [differential.json](differential.json). The original is a comparison point, not ground truth.

**Hand checks, kept separate:**
* Preselected: 10 true caller/callee pairs and 5 prohibited pairs (one pair may have multiple sites). Both graphs recovered 10/10 true pairs. Original linked 3/5 false pairs; Rust 0/5. Among them: a TS array's `push` pointing to an unrelated R function, and an unimported Python name in another module. This is a tiny, non-random test, not a corpus-wide precision/recall estimate.
* Post hoc: original correctly linked `caller` in `kernel-parity/torture.kt:181` (`val w = WidgetK(1); w.render()`) to `WidgetK.render` (line 75). The Rust syntax-only graph missed it. Original also correctly linked `drive` → `app::detail_probe` in `kernel-parity/torture.cpp:140`; Rust missed it. A narrower resolver can make both fewer wrong links **and** fewer correct links. Missing edges are not proof that changes are safe. Check unsupported cases with source, compiler index, IDE references and tests.

**Languages and functionality.** Native language IDs: TS, TSX, JS, JSX, Java, Python, Go, C, C++, Rust, C#, Ruby, PHP, Swift, Kotlin, R, Lua, Luau, Scala, Dart. Upstream's registered language-extractor table additionally includes Pascal, Objective-C, CFScript, CFQuery, COBOL, VB.NET, Erlang, Solidity, Terraform, ArkTS and Nix. Detecting a header as Objective-C is not equivalent to having an Objective-C extractor. Upstream heuristics for React/Svelte/Astro/Vue, Express/NestJS, Cargo workspaces and other frameworks aren’t replicated in full. Additional upstream scanners/special cases/config dialects are not covered by native-count claims. Nine MCP tool names do not imply byte-identical result schemas, ranking or full client/plugin compatibility. Tests and attached outputs concern Linux x86_64; no separate native OS/client acceptance claimed.

## Reproduce

From repository root, build with Rust/C toolchain (plus C++ scanner requirements of locked dependencies). Cargo dependencies must already be cached for a completely disconnected build:

```sh
cargo build --locked -p spannercg
cargo test --workspace --locked
python3 verification/service_smoke.py target/debug/spannercg
```

Compiler-generated cross-repo QA only: Python 3, Node, npm (not runtime dependencies). No public deployment, private code or Google credentials:

```sh
W=$(mktemp -d)
npm install --prefix "$W/compiler" --ignore-scripts --no-audit --no-fund @sourcegraph/scip-typescript@0.6.2 typescript@5.9.3
python3 verification/real_ts_scip.py target/debug/spannercg "$W/compiler/node_modules/.bin/scip-typescript"
```

Real upstream vs Rust, against the same source bytes. Upstream alone needs Node/npm + dependencies (we used Node v24.24.0, Vitest 2.1.9). Run against an isolated temporary working directory; this test deliberately selects SQLite/JS-WASM, no cloud, daemon, or optional native acceleration:

```sh
W=$(mktemp -d); R=$PWD; mkdir -p "$W/home"
git clone https://github.com/cloudspannerecosystem/spannercg "$W/original"
git -C "$W/original" checkout --detach 0be8aa41994daa80a3f2262bed4c6ff12dc4494b
(cd "$W/original" && npm ci --ignore-scripts --no-audit --no-fund && npm run build)
python3 verification/prepare_corpus.py "$W/original" "$W/node-input" --manifest "$W/manifest.json"
python3 verification/prepare_corpus.py "$W/original" "$W/rust-input"
cmp "$W/manifest.json" verification/corpus-manifest.json
HOME="$W/home" XDG_CONFIG_HOME="$W/home" SPANNERCG_NO_DAEMON=1 SPANNERCG_KERNEL=0 SPANNERCG_WORKERS=2 \
  node "$W/original/dist/bin/codegraph.js" index "$W/node-input" --quiet
target/debug/spannercg --db "$W/rust.sqlite" --repo corpus index "$W/rust-input" --store-source
python3 verification/compare_graphs.py "$W/node-input/.spannercg/spannercg.db" --rust-db "$W/rust.sqlite" --repo corpus --samples
python3 crates/kernel/packaging/grammar_pack.py verify --raw-dir "$W/original/codegraph-kernel/third_party/grammars"
(cd "$W/original" && HOME="$W/home" XDG_CONFIG_HOME="$W/home" SPANNERCG_NO_DAEMON=1 SPANNERCG_KERNEL=0 SPANNERCG_WORKERS=2 npm test -- --maxWorkers=1 --minWorkers=1 __tests__/cli-node-command.test.ts __tests__/cli-query-command.test.ts __tests__/graph.test.ts __tests__/identifier-segments.test.ts)
```

Observed results: four selected upstream smoke suites, 55/55 (32 graph, 16 identifier segmentation, 5 node CLI, 2 query CLI); Rust suite passed; [service smoke](service-smoke.json); [TypeScript SCIP](typescript-scip.json); [original-only baseline](upstream-baseline.json); [Rust index report](rust-index.json). Pinned 12-case upstream Elasticsearch evaluation, end-user LLM agent benchmark, corpus-wide correctness labelling and performance profiling were **not** run. The two test suite counts are different test sets, not equivalent scores.

## Deferred acceptance work

- [x] Pin source bytes and a baseline; independently compare raw extractor and published graph, report errors, negative controls and disagreement examples.
- [x] Check exact SCIP identities across independently built npm packages; check ambiguous duplicate packages and pass-by-reference vs invocation.
- [x] Check independent stdio/HTTP readers, retained source after removal of checkout, stale/changed/deleted file and authorization behavior.
- [x] Review each implemented slice and rerun targeted and integrated suites.
- [ ] Port remaining language, compiler/framework integrations and deployment features where required; design explicit isolation and policy if sharing across mutually untrusted tenants.
- [ ] Compare on real target repos with derived per-language gold, exact-issue/agent benchmarks, per-query costs and timings. No claim beyond the reported fixture.
