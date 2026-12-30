# Index and query reference

## Check the installed version

`codeweave version`, `-v`, `-version`, `--version` and `-V` as standalone invocations report the same Codeweave release, not the SpannerCG package version. An option after a command is not a top-level version shortcut. Structured results stay plain JSON even with `FORCE_COLOR`; `--no-color` is accepted before or after a read command. Use `serve --mcp` to read published snapshots. `--no-watch` makes that intent explicit; stdio never starts a watcher or selects a database from client workspace hints.

## Choose a database and repository

`--db FILE` overrides `SPANNERCG_DB`. The default is `.spannercg/index.sqlite3` relative to the process working directory. Use an absolute path for readers in different checkouts. `--repo ID` overrides `SPANNERCG_REPO`. Writers require that ID or a `repoId` in the checkout's `spannercg.json`. With exactly one indexed repo, readers can omit the ID. A default repository is not an access boundary.

```json
{"repoId": "acme/payments", "exclude": ["**/__fixtures__/**", "generated/**"]}
```

`census /absolute/checkout` reports indexable files, language counts and suggested exclusions without publishing anything. The scanner applies project configuration and repository ignore files. The [language detector](../crates/extract/src/language.rs) and [template detectors](../crates/extract/src/templates/) show what the current binary recognizes. Recognition does not imply compiler-level resolution, feature-complete framework analysis, or perfect upstream parity.

`codeweave check-root /absolute/checkout` reports `allowed` and a refusal reason, without scanning files or opening the graph. Indexing refuses a filesystem root, the current user's home or an ancestor, designated private locations such as `~/.ssh` and `~/.aws`, and protected system directories. Ordinary repositories below home and temporary project directories remain eligible. This preflight is not a permission grant or a guarantee about future filesystem changes.

To apply the displayed census exclusions, run `codeweave census /absolute/checkout --write` (`--yes` is an alias). Only missing patterns are appended to `exclude` in `spannercg.json`; other settings survive. No DB is opened. Re-run the census to see which files remain.

To detach a checkout mapping without destroying a shared database: preview `codeweave --repo acme/payments uninit /absolute/checkout`, then repeat with `--apply`. Only the matching `repoId` is removed; hooks, database files and other settings are not. Use `drop-repo` for a separately authorized graph deletion.

## Publish and refresh

`index` and `sync` read and hash candidate sources, reuse unchanged extraction results, then publish the whole repository atomically (including deletions). A failed publication leaves the preceding revision intact. File-level parser diagnostics are not transaction failures. They are not delta-only database writes. [Watch mode](daemon.md) is optional.

* Full text is opt-in on **each** publication. Omitting `--store-source` on a subsequent sync removes retained source and its text-search index from ordinary reads. Symbols, signatures and documentation can still be sensitive. A logical deletion does not securely erase database free pages, WAL files or backups.
* For compiler evidence, generate an [SCIP index](https://github.com/sourcegraph/scip) for this checkout using a trusted compiler toolchain (e.g. [TypeScript](https://github.com/sourcegraph/scip-typescript), [Python](https://github.com/sourcegraph/scip-python), [Go](https://github.com/scip-code/scip-go), or [rust-analyzer](https://github.com/rust-lang/rust-analyzer)). Pass `--scip /path/to/index.scip` during publication; repeat for each toolchain. Codeweave does not run project builds, upload code, fetch semantic indexes or need a Sourcegraph server. Keep SCIP inputs current and complete when syncing. `--no-scip-guard` explicitly allows losing compiler coverage.
* Across repositories, links need unambiguous exact compiler symbol identities. Same-looking names or different package versions are not evidence of a shared target. Syntax-based local heuristics should be checked against code or compiler output.
* For a graph originating from immutable local Git objects rather than a mutable checkout, use [index-commit](daemon.md#working-copies-versus-immutable-objects). `status` includes the graph revision and optional origin information.
* SQLite writer setup migrates schema v2/v3 to v4; read-only processes never migrate. Back up the DB consistently first, stop existing writers and run `codeweave --db /absolute/team.sqlite setup`. This schema cannot import upstream Spanner storage; index the source checkout again.

`sync /absolute/checkout --no-store-source` explicitly revokes previous source retention on the next atomic publication, while keeping symbol metadata. It conflicts with `--store-source`. This is logical removal from the active database, not secure erasure of old backups.

Local `status --json` reports the Rust version, selected archive path, and the time of the published revision in UTC (second precision). A missing archive is not created; an existing invalid archive is an error. Querying the MCP status tool does not expose the operator’s local archive path.

Rust SDK: hold a `Store::read_view()` and call `view.nodes_by_ids(repo, &ids)` to read exact IDs from one repository revision. Missing IDs are omitted; duplicates produce one result. Each batch accepts at most 4,096 IDs and 1 MiB of UTF-8 IDs in total. No request decodes more than 16 MiB of stored node records, or any single record over 1 MiB. The projected map is limited to 2 MiB of raw strings including key copies, before serialization. It contains no source, signatures or free-form metadata. Over-budget or corrupt input fails the whole result, not just its tail.

Generated Spring configuration declarations use `spring-value:<32 lowercase hex digits>` for `@Value` and `spring-cp:<32 lowercase hex digits>` for `@ConfigurationProperties`. Their node kind remains `constant`. Existing archives can be read unchanged; the next index or sync publishes a new derivation and changes the IDs and incident edge endpoints of those generated nodes together. Ordinary extractor IDs are unaffected. There is no old-ID alias; cache identities with the repository and revision, and reacquire changed declarations by file, annotation kind, key and source location.

Generated, graph-published mobile declarations use `expo-module:<32 lowercase hex digits>`, `rn-export:<32 lowercase hex digits>`, and `fabric-component:<32 lowercase hex digits>` for admitted Expo modules, generated React Native exports, and Fabric component specifications respectively. The digest includes the original kind, path, semantic tag, qualifier, name and UTF-16 source location, with each field length-framed. Existing archives remain readable until the next publication, when the new derivation changes these generated IDs and their incident endpoints together. Ordinary Java/Kotlin declaration IDs, noncallable registration sites, and standalone syntax-candidate IDs retain their established identities. No old-ID alias is provided; cache identities with the repository and revision and reacquire changed declarations by file, kind, name and source location.

The Linux C# source-only extension receiver profile can link a niladic
`builder.Services.Register()` to its indexed static extension declaration
when the explicit typed parameter, direct public property's declared type,
plain namespace import and extension parameter agree in a complete held
project-marker scope. This is heuristic declaration navigation, not a
runtime or classpath result. Competing or unsupported declarations,
same-name receiver members (including implicit System.Object method names), compiler-owned sources and omitted source
competitors veto the profile. A project marker establishes a source scope;
Codeweave does not evaluate MSBuild or load assemblies for this inference.
Existing archives remain readable; index or sync publishes the new
derivation and its qualified edges.

The same declared property receiver evidence can also link a direct public
nonstatic niladic void method on that exact sealed receiver, even without
a namespace import. An existing indexed call at the occurrence takes
precedence. Unsupported same-name members and overloads do not fall back
to extension lookup; inherited, implicit Object and compiler-owned
declarations remain outside this source-only profile.

The same Linux property receiver profiles admit one nonnegative, bounded,
unsuffixed decimal integer token of type `int` in a direct call such as
`builder.Services.Register(1)`, matched only to an exact plain `int`
parameter on the independently qualified extension or instance declaration.
The new edges record `argumentShape: "int32-literal-decimal"`; prior niladic
edge metadata is unchanged. No argument expression evaluation, numeric
conversion, named argument, suffix, unary sign, optional or variadic
parameter, generic inference or overload selection is inferred. Unsupported
statements withhold that caller body, and unsupported or competing same-name
receiver members still veto extension fallback.

## Embedded checkout opt-in (macOS and Linux)

`codeweave project-config /canonical/checkout` reads only the local `spannercg.json`, not project files or an archive. To preview adding an ignored embedded repository, run `codeweave project-config /canonical/checkout --add packages/plugin`; repeat with `--apply` to persist it. The editor accepts literal, nonhidden relative directories, not glob patterns. It preserves unrelated settings, rejects invalid existing settings, and does not index anything by itself. Use a subsequent `codeweave --repo ID index /canonical/checkout` to publish a new revision. Explicit excludes, built-in exclusions, symlinks and linked Git worktrees still do not become eligible through this setting.

The inspector also reports the effective `include`, `exclude` and `extensions` consumed by the scanner. Include and exclude preserve gitignore ordering, comments, negation and escaped spaces. An include can select an otherwise ignored file; it cannot override an explicit project exclusion. Extension keys match one suffix, case-insensitively: `{"extensions":{"H":"cpp","foo":"typescript"}}` reports `.h` and `.foo`. A mapping changes parsing, not file admission.

A missing config uses defaults. A malformed, oversized or nonregular config, an ambiguous pair such as `h` and `.H`, a compound suffix or an unknown language fails the operation; a failed sync leaves the published graph intact. The policy accepts at most 1 MiB, 4,096 combined rules (4 KiB each) and 256 suffix mappings. Configuration is read relative to the selected checkout; a symlink or hard link is not a substitute for its config. The scanner verifies the open file and its name across the read. It does not lock the entire checkout against subsequent edits.

In the Rust SDK, both `repo_id` and `repo_id_held` return `Ok(None)` for a missing config or a valid config without `repoId`. A linked config, even a dangling link, returns `Err`; it is not “no repository selected.” Providing `--repo` chooses the ID but does not bypass policy validation on a full index.

`index --quiet` suppresses a successful report, not diagnostics on failure. Worktree and immutable Git-object publications record their graph and provenance together. A failed operation does not silently replace the graph or recreate an archive with an unknown schema.

## Optional prompt hook

`codeweave --db /absolute/team.sqlite --repo acme/payments prompt-hook` reads one local `UserPromptSubmit` JSON event on stdin. The hook separates multilingual structural keywords from repository evidence. An exact declared code token, a rare cluster of matching declaration names, or two independent words on one declaration can return up to five names, paths, lines and kinds from one published revision. A keyword alone, a brand-shaped token without its declaration, a filename, or one incidental segment does not trigger a hint. Empty stdout means no context was contributed, not a proof of absence. The hook never exports the input prompt or indexed source, walks an event-supplied directory, writes an index, or auto-installs itself. This is intentionally narrower than upstream's cross-workspace source injection.

## Choose a query

All examples use the repository selected by `--repo` or `SPANNERCG_REPO`.

| Command | Result |
| --- | --- |
| `query calculateInvoice` | Matching symbol names. Search terms can include `kind:`, `lang:`, `path:` and `name:`. |
| `callers calculateInvoice` / `callees calculateInvoice` | Indexed incoming/outgoing references. Use `--file` for overloaded names. |
| `impact calculateInvoice --depth 3` | Bounded reverse traversal of indexed relationships. |
| `affected src/payments.ts` | Reachable test-shaped files in the static graph; not measured runtime coverage. |
| `node --file src/payments.ts --offset 10 --limit 20` | Numbered lines from the retained revision; no fallback to live filesystem reads. |
| `code-search 'status: failed' --path src --limit 10` | Case-insensitive literal search over opted-in file contents. |
| `files`, `repos`, `status` | Inspect published files, repository IDs and the selected repository's counts/revision. |

Literal search is single-line, 3 Unicode characters minimum, 256 UTF-8 bytes maximum. `--path` is an exact file or directory prefix, not a glob. An embedded SQLite FTS5 trigram index selects candidates; the matcher verifies original lines and reports original-case content, one-based line numbers and zero-based UTF-8 byte spans. Results are limited to 1–100 lines and scans to 256 candidate files/16 MiB. Check `truncated` and `indexedSourceFiles`; an empty result from a limited or metadata-only index does not prove a string is absent. This is not Zoekt, a regex engine, or a token-savings benchmark.

Dotted Python package-module function names such as pkg.handlers.persist use an exact indexed regular-package path after existing declared symbol identities miss. This structural navigation requires the indexed __init__.py package chain and a unique top-level function in the ordinary module file; namespace/src-layout aliases, initializer modules and competing indexed module/package/stub paths are withheld. It does not evaluate Python imports or runtime search order.

Reflection, dependency injection, runtime routing and incomplete compiler indexes can hide real callers. `truncated` indicates a known limit, not a guarantee of graph completeness when false. See [verification](../verification/README.md) for corpus-specific measurements and counterexamples.

### Repository-local graph inspection

Use the explicit, read-only local graph adapter for a published repository:

```sh
printf '%s\n' '{"operation":"dependencies","path":"src/a.ts"}' |
  codeweave --db graph.sqlite --repo demo navigate-index
printf '%s\n' '{"operation":"cycles"}' |
  codeweave --db graph.sqlite --repo demo navigate-index
```

Add `--revision REV` to require the exact current published revision (not a
historical lookup). The reply contains `repo`, `revision`, `partial` and
`result`. The same adapter is available through the
[explicit local MCP navigation grant](mcp.md#optional-local-graph-navigation).

Call `store.read_view()?.local_graph(repo)?` for one read-only, revision-pinned model.
`graph.inspect(op, &args)` accepts `context`, `ancestors`, `children` and `metrics`
with `{"id":"…"}`; `dependencies` and `dependents` with `{"path":"src/a.ts"}`;
`cycles` with `{}`; and `unreferenced` with optional `{"kinds":["function"]}`.
Use the recorded ID, not an ambiguous short name. On CLI/MCP include the
`operation` field, use an exact indexed repository-relative path, and omit
`kinds` for function/method/class or supply an empty array for none. No source
text is needed.

The revision-pinned full adapter also accepts `{"operation":"interfaceFamily","id":"ts-interface-method:…"}` (SDK: `store.read_view()?.navigate_local(repo,"interfaceFamily",&args)`, with `id` and optional boolean `includeDirectNamedEsm` in the arguments). Use the exact native indexed declaration ID from Node/search evidence, not a short name. The initial profile admits only direct same-file TypeScript/TSX `implements` clauses with exact raw indexed evidence. Distinct admitted classes and unique indexed direct nonstatic same-name member counts are separate. Omitted cross-file and unqualified sources are counted separately; samples cap at eight. More than 512 direct incoming evidence sites or over 4 MiB of selected file facts is an error, not an apparently exact sampled count. Unsupported/ambiguous declarations, stale revision, compiler-owned source, and non-signature IDs are not resolved by spelling. The operation reads no source and asserts neither signature compatibility, inherited or omitted members, nor runtime dispatch.

The default same-file result is unchanged. Explicit `includeDirectNamedEsm: true`
adds qualified cross-file evidence only when the exact relative single named
import (including statement-level `import type` and aliases) matches the indexed
import signature, raw module/local/implements coordinates and direct resolver
edges for that file and the selected interface. It also checks for competing
**indexed** relative module paths. It does not interpret source omissions or
actual compiler/loader resolution. The expanded result reports
`sameFileDeclaredClassCount`, `admittedCrossFileSources`, the remaining
`omittedCrossFileSources`, and the authority scope. Only admitted classes count;
barrels, namespace/multi/default imports, package/config aliases, compiler-owned
and unsupported paths stay omitted. Import signatures are internal indexed
metadata, not returned text. The expanded profile reads at most 32 distinct
indexed fact files including the interface file, at most 4 MiB each and 16 MiB
aggregate; the existing 512 incoming-site and eight-sample bounds remain.
Over-budget evidence refuses the request rather than guessing a count.

These are observations of the indexed repository, not observed runtime calls.
File dependencies exclude self and containment. A returned cycle follows real
directed file dependencies; witnesses need not enumerate all elementary cycles.
Cycles cap at 128 witnesses or 4,096 total file entries, with `truncated` set on
overflow. Metrics count individual stored edge sites. Ancestor queries return an
error, not a guessed depth, for ambiguous or cyclic containment. An unreferenced
candidate must be explicitly non-exported and have no non-containment local
incoming edge. External callers, unresolved references and omitted source are
not proof a candidate is dead. `partial` means at least one selected file has a
diagnostic; false is not a promise of complete language resolution.

The fixed load limits are 16,384 files, 32,768 nodes, 131,072 explicit edges
plus SCIP references, 32 MiB of measured encoded facts/identities and a 64 MiB
expanded-site string accounting budget. An oversized query fails instead of
presenting a sampled graph as complete. Inspect results have a 512 KiB JSON
budget (512 bytes reserved for fixed result labels). Only public identity/site
fields are emitted; signatures, docstrings, metadata and retained source are not.

## Git visibility of a default archive

On macOS and Linux, a successful local setup or initial publication at the default
`.spannercg/index.sqlite3` creates `.spannercg/.gitignore` if that entry is absent.
Its five anchored names cover the archive, SQLite WAL/SHM/rollback journal, and writer
lock. Other files (including your notes and the ignore file itself) remain visible
to Git. This does not untrack files you already committed. Existing ignore entries
are never read or overwritten, readers never repair them, and a custom database
path does not change Git policy in its directory. The private default directory
must be real, same-user-owned, and not writable by other users. The ignore-file
installation happens after SQLite setup/publication and is not part of that transaction.

### Census versus a preview

`codeweave census .` counts files admitted by the current policy. It does not parse every file or prove it will produce declarations. `rolesByLanguage` splits those files into code, tests, fixtures and generated-looking names. A filename such as `generated/mock_store.go` is a hint, not proof of generated code; it remains searchable. A matching fixture directory takes precedence in the census.

`codeweave census . --preview --preview-exclude 'testData/'` does not edit the checkout or graph. Compare `indexableFiles` (current admission) with `preview.projectedFiles` (after the extra ordered ignore rules). The preview returns at most ten two-component directory groups and a total group count. Limits are 128 additional rules, 100,000 admitted paths, 16 MiB of path names and 4,096 projected directory groups. An over-limit preview is an error, not a purported complete count. Ordinary census results are not silently sampled.

Full scans, scope checks and the watcher treat only the exact conventional runtime components `.spannercg`, `.spannercg-win` and `.spannercg-wsl` as Codeweave data directories. A project folder such as `.spannercg-notes` is not ignored solely for that prefix. This does not select or relocate an archive: pass `--db` to choose another file.

### Local SDK: source observations and large symbol sets

Use `codeweave_cli::observe_source(&view, repo, path, None)` for archived evidence only. Passing an explicit matching checkout is a separate, local authority: the result reports `matched`, `drifted`, `absent` or `notInspected` independently of the returned text’s origin. Same size and modification time are not enough to establish a match. If live bytes differ, the result contains only retained bytes whose digest matches that revision, or no text. Protected YAML and properties values are withheld. Unsafe names and linked/replaced inputs fail closed. A verified sample is not a lasting guarantee about a mutable checkout. The existing MCP service never accepts a checkout path; local `node` still prefers the retained snapshot without inspecting disk.

`cg_core::ReadView::visit_node_ids_by_kind` scans one published repository and one kind with a live SQLite cursor. The callback may resolve an ID in the same read view without seeing a concurrent publication. `Complete`, `Limit` and caller-requested `Stopped` are distinct. At most 100,000 IDs of up to 4 KiB each can be visited per call; raw metadata and source are not streamed. `Store::optimize_planner` is writer-only SQLite planner maintenance, not a graph clear, rebuild or WAL checkpoint.

### Explicit local WAL maintenance

`index` and `sync` accept `--defer-wal`, which scopes autocheckpoint deferral to the selected writer operation and restores the previous connection setting. If SQLite refuses restoration, the error explicitly warns that publication may already have committed. The default does not change. On success, the optional `walMaintenance` receipt describes one non-waiting-for-locks checkpoint attempt (or why no size-triggered attempt was needed). Set `SPANNERCG_WAL_VALVE_MB` to a number in 1–2048 MiB to choose the threshold; otherwise it scales with the logical database size between 256 and 2048 MiB. A long-lived reader may prevent truncation. This is not a storage quota or a claim that a single transaction's WAL fits under the threshold. No extra graph commits or background checkpoint worker are introduced.

`codeweave --db PATH repair-indexes --yes` is an explicit existing-archive maintenance command on macOS and Linux. It validates the held archive, canonical structural table declarations and recognized index definitions, then creates only missing built-in indexes in one transaction. It refuses incompatible definitions rather than deleting them. It does not initialize, migrate or replace a missing/damaged database. Readers never perform repair.

For `watch` and `daemon`, `SPANNERCG_WATCH_DEBOUNCE_MS` accepts integral milliseconds between 100 and 60,000 (scientific notation allowed), with the established 400 ms default on invalid/missing input. Explicit `--debounce-ms` wins and permits 25–60,000 ms. A configured quiet window governs even a one-file event; the implicit default retains the 300 ms small-batch shortcut. Periodic recovery and retries are separate. This changes scheduling only, not project configuration or source visibility.

### Local portal navigation

`symbol-uses NAME --graph` groups recorded incoming relations by exact declaration ID rather than merging same-name definitions. Results contain up to eight roots, 24 indexed rows per root and 96 rows total, with an explicit truncation indicator and a 256 KiB serialized response limit. Use `symbol-uses ID --expand --at-revision REVISION` to expand one exact identifier in the selected repository. These are materialized, same-repository sites, not proof of runtime calls or resolution of deferred cross-repository SCIP references. Heuristic semantic qualifiers require a current publication certificate. `symbol-uses --hint` is a bounded sample of at most 512 edges, not a global frequency ranking.

The optional authenticated dashboard accepts explicit JSON modes `graph`, `expand`, `suggest`, `viewer` and `hint` for a named repository. Existing snapshot and source-retention rules apply; the dashboard cannot read arbitrary files or other repositories. These modes do not add a default MCP tool grant.

### Explicit repository lifecycle and scan evidence

`codeweave --db PATH setup` remains archive-only and idempotent. Explicitly
initialize an absent named scope with `setup --create-repo ID`. Its status is
`repositoryState: unindexed` with `lastIndexed: null`: empty queries are valid,
but there is no published scan or checkout binding. An unknown repository
remains an error. Index or sync normally to publish it.

On macOS and Linux, an explicit owner can reconstruct damaged derived rows of a
currently certified metadata-only ordinary native JS/TS publication:

```sh
codeweave --db /absolute/graph.sqlite --repo project \
  repair-derived /absolute/checkout --at-revision cg1-ast:EXACT_PUBLISHED_DIGEST --yes
```

This is deliberately narrower than reindexing. All paths and selection flags
must be explicit; the archive already exists, its schema and current ordinary
full-publication certificate must be recognized, and the same bound checkout
must have exactly the unchanged admitted path/language/content manifest. The
first tranche is a bounded plain ordinary JS/TS checkout with no other inputs
except unconditional scanner-hard-excluded directories. Config, manifests,
auxiliary inputs, unsupported source, links among admitted files, retained
source, SCIP, stale proof, target rank hints and ambiguous cascade ownership
are refusal cases. A different repo's correctly scoped retained facts or rank
hint are not modified. No implicit archive creation, schema migration, global
deduplication/FTS salvage, source retention, automatic sync/daemon repair or
remote tool is added.

The command re-extracts all certified ordinary sources, bypassing old raw
cache and the no-change publication shortcut. It requires fresh ordinary
proof equality and reconstructs attributable rows in one existing-writer
transaction, with exact same-revision and external-commit fences. New readers
see rebuilt SQL projection and the same source revision; an already pinned
SQLite reader retains its earlier snapshot. An observed precommit source or
archive identity change or actual SQLite failure aborts the transaction. This
is not an all-filesystem atomic snapshot, a promise to heal arbitrary database
corruption, or a claim that checkout contents remain fresh after the final
successful source sample.

On macOS and Linux, `clear-repo ID --at-revision REV --yes` logically removes
that selected scope's graph, retained source and associated evidence, leaving
a fresh unindexed identity. It refuses missing, changed or invalid archives
and stale revisions; it does not drop the repo or erase unrelated rows. An
existing read transaction can still see its previous snapshot. Clear is not
physical secure erasure of SQLite pages, backups or readers' copies.

On supported Linux hosts, an explicitly selected file-local publication may
start an absent archive or an existing unindexed repo without a full scan:

```sh
codeweave --db /absolute/graph.sqlite --repo project \
  sync /absolute/checkout --path app.yaml --path view.twig
```

The initial profile accepts `.yaml`, `.yml`, `.twig` and `.properties` only
when both the native language detector and the file-local syntax/fact
certifier agree. YAML must be syntactically complete without tags, anchors,
aliases or directives; properties must have explicit simple keys; Twig is
limited to literal text and simple identifier/member substitutions. The
published graph contains only source-free file tracking and certified local
configuration key nodes, not application-wide resolution. The checkout and
archive parent must already be canonical, the archive outside the checkout,
and the explicit selected scope must have no unsupported policy, manifest,
links or ambiguous names. Entry spelling, held inode and directory casefold
state must be proved on supported Linux filesystems; other platforms are not
currently supported by this profile. Ordinary index and sync are unchanged.

Each publication is bounded to 256 named files, reads only those admitted
source bodies, does not enumerate unselected siblings, and stores neither source
text nor full-scan, rank or compiler-overlay qualifications. Status reports
`index.state: publishedUnqualified`, `index.scan: null`, and
`index.scope.kind: fileLocalSelected` with the admitted count. This is not a
whole-checkout completeness or freshness claim. A same-set repeat can update
or no-op the exact selected publication; different paths, stale or invalid
proof, incompatible archive, policy, content or identity cause refusal.
An explicit normal full `index /absolute/checkout` can replace this scope
under the normal full publication policy. `repair-derived` requires its own
ordinary full-publication proof and cannot treat this selected scope as one.
A pinned reader retains its own prior transaction. Publication fences the
held source and archive through the last precommit check, which does not make
filesystem changes after that check atomic with SQLite.

Status `index.state` is `unindexed`, `publishedUnqualified`, `complete` or
`partial`. A full publisher attaches bounded scan accounting in the same graph
transaction. The count of considered files is the sum of actually indexed,
unsupported, oversized and binary files under that scan's policy; diagnostic
files are a subset of indexed files. Complete refers to that supported policy
scan, not exhaustive language resolution or a fresh checkout. Historical,
manual and selected-file publications without a full receipt are unqualified.
A subsequent explicitly requested full no-op scan can report its own measured
`publicationScan` while `published: false`; its counters are not newly committed
evidence. The status receipt belongs to the last actual publication, not
current disk contents or a live writer. No durable intermediate "indexing"
marker is written. A writer killed before commit leaves the old revision intact.

### Declared Nuxt 3 component navigation

On Linux/macOS, a full scan can link a literal Vue template component tag to its unique admitted default Nuxt 3 source path (for example `MediaCard` to `components/media/Card.vue`). This is a static `possible_module_source_target` hint at the extracted tag coordinate, not a synthesized import, invocation or verified runtime registration. It is available for root `components/`, `pages/`, `layouts/` and `app.vue` in a bounded project declaring a single exact/caret/tilde Nuxt 3 version. Configuration must be absent or a literal empty/default `nuxt.config.ts`; workspace/module/plugin/layer markers, custom configuration, unsupported path/casing, local/import bindings, complex template/script syntax, nested package boundaries, unsafe or omitted component entries and SCIP-covered endpoints abstain. The initial subset accepts a top-level literal template and absent or simple const-only setup script. The fixed component directory inventory is metadata-only and capped at 256 entries and 64 eligible Vue sources, with at most eight nested directories and 256 KiB per accepted Vue source. The reused declaration reader is bounded to 1 MiB before the stricter acceptance limit. Only already admitted source bytes are verified against their indexed digest; excluded component bodies are not loaded. Existing generic explicit-import edges take precedence. No Node/Nuxt project command runs, no source-retention policy changes, and no selected-file/derived-repair authority is granted.

### Declared C registration-table navigation

A narrow static C registration table can provide a reference from the table's
file to a compatible handler in another translation unit. The consumer and
provider must include the same admitted literal sibling header declaring the
handler. The supported local layout is a pointer-to-const-char label
followed by one primitive function-pointer field, with a fixed-size static array
and exact positional rows containing simple string labels and handler names or
addresses. For example:

```c
#include "callbacks.h"
struct command { const char *name; void (*proc)(int); };
static struct command table[2] = {
    { "get", handle_get },
    { "set", &handle_set },
};
```

The relation is a heuristic function-value reference at the original identifier,
not a call or proof of runtime dispatch. Other layouts, C++ aggregates, macros,
casts, missing or ambiguous declarations, conflicting source authority and
disabled value references remain outside this profile.
