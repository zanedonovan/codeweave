# Index and query reference

## Choose a database and repository

`--db FILE` overrides `SPANNERCG_DB`. The default is `.spannercg/index.sqlite3` relative to the process working directory. Use an absolute path for readers in different checkouts. `--repo ID` overrides `SPANNERCG_REPO`. Writers require that ID or a `repoId` in the checkout's `spannercg.json`. With exactly one indexed repo, readers can omit the ID. A default repository is not an access boundary.

```json
{"repoId": "acme/payments", "exclude": ["**/__fixtures__/**", "generated/**"]}
```

`census /absolute/checkout` reports indexable files, language counts and suggested exclusions without publishing anything. The scanner applies project configuration and repository ignore files. The [language detector](../crates/extract/src/language.rs) and [template detectors](../crates/extract/src/templates/) show what the current binary recognizes. Recognition does not imply compiler-level resolution, feature-complete framework analysis, or perfect upstream parity.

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

## Optional prompt hook

`codeweave --db /absolute/team.sqlite --repo acme/payments prompt-hook` reads one local `UserPromptSubmit` JSON event on stdin. Verified indexed symbol names or name segments produce bounded JSON guidance (up to five symbols); no matches produce empty stdout. The hook never exports the input prompt or indexed source, walks an event-supplied directory, writes an index, or auto-installs itself. This is intentionally narrower than upstream's cross-workspace source injection.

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

Reflection, dependency injection, runtime routing and incomplete compiler indexes can hide real callers. `truncated` indicates a known limit, not a guarantee of graph completeness when false. See [verification](../verification/README.md) for corpus-specific measurements and counterexamples.
