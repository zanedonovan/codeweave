# Local CLI compatibility

The default `codeweave` and `spannercg` commands still return Codeweave's versioned JSON envelope. `--json` / `-j` makes that envelope compact. This includes `query`: existing clients do not need to change.

For a **local macOS/Linux checkout**, `-p <checkout>` on these three commands selects the upstream-style interface explicitly:

```sh
codeweave --db graph.sqlite --repo demo index ./repo
codeweave --db graph.sqlite --repo demo node -p ./repo -f src/util.ts
codeweave --db graph.sqlite --repo demo node -p ./repo setState -f a/state.ts
codeweave --db graph.sqlite --repo demo query -p ./repo parseToken --json
codeweave --db graph.sqlite --repo demo affected -p ./repo --quiet "$(cd repo && pwd -P)/src/util.ts"
```

- **Node:** `-f` or a path positional prints numbered lines. A bare symbol prints its indexed location. A pinned, unique definition also prints its body. Multiple definitions are listed without guessing which body was intended. `--symbols-only` skips source. Byte/line limits apply. An indexed, retained body is labeled as a snapshot even if worktree bytes have since changed. If no body was retained, only this local command may read the explicit checkout. Its directory identity must match the binding written by the indexer, the selected file must be present in the same graph revision, and the digest of the bytes actually displayed must match the index. Changed or missing files, non-regular files, symlinks inside the lookup path, and foreign checkouts fail closed.
- **Query:** human output has no percentage. With this profile, `--json` returns an array of `{node,score}`. Scores are Codeweave's stage-specific evidence (exact name/qualified-name match 1.0; FTS5 weighted BM25 magnitude; substring fallback prefix 0.9 or infix 0.8; metadata-only filtering 0.0). Exact, FTS, fallback and non-generated-source priority also affect result order. Do not compare scores across stages, projects, engines or revisions. Numeric agreement with upstream's different ranking model is not promised.
- **Affected:** normalizes repo-relative, `./`, separator variants, and absolute paths below the selected checkout. Changed paths are identifiers: a file may already have been deleted. Foreign absolute paths, parent traversal and ambiguous checkouts are rejected. No target file is opened for impact analysis. A nonempty custom `--filter` in this explicit profile follows the pinned original CLI's unanchored wildcard conversion: `*` does not span a slash and `**` spans one or more characters, so `e2e/*.spec.ts` also finds reachable tests in nested packages. It can also match path substrings (for example `not_e2e/faux.spec.ts`) and partial filename endings (for example `cart.spec.ts.extra.ts`); `?` retains its original regex optional-quantifier meaning, not single-character glob syntax. Filters are bounded and invalid expressions are rejected; an empty filter uses the default test-name policy. Quantified astral Unicode literals (whose JavaScript UTF-16 semantics differ from Rust) are unsupported. Arbitrary JavaScript regex-engine behavior is not promised. The native/archive profile without `-p` keeps its previous glob matcher, including native empty-filter semantics.

The private checkout binding is not emitted by `status`, shared through MCP, or inherited by an `index-commit` snapshot. Older databases, copies of a project at a different location, and snapshots replaced by another producer need a working-tree `sync` before using this profile. A read by MCP (even with a configured `projectPath`), HTTP, or native JSON reads only the stored index; `-p` is not a switch for those services to read local source. `--store-source` is still off by default.

This model assumes a trusted local index writer and database: an attacker who can rewrite the SQLite database can forge its evidence. A successful verified-checkout result means the bytes displayed matched the file hash at the pinned SQLite read revision. It does not mean every file is up to date, or that a native/MCP read will inspect the worktree.

The separate local task-context profile `codeweave --db graph.sqlite --repo demo context 'parse token' --checkout-source ./repo --markdown` allows digest-matched snippets without storing source. Explicit command-line DB, repo and checkout selection are required; environment defaults do not grant this profile. It is supported only on identity-bound Unix archives. The selected checkout and one published read view stay pinned. Snippets use existing context ranking and bounds, at most eight unique attempted files of at most 256 KiB each, and are labelled verified checkout samples at the indexed digest. Missing or drifted files contribute no text; protected/configuration source remains withheld, unsafe links and changed identities fail closed. No retention, indexing, cached source or remote service authority is added. Default context, MCP, HTTP, daemon, and Explore remain archive-only. `--no-code` conflicts with this explicit profile.

## Which checkout does this graph represent?

On macOS or Linux, compare two local directories without opening a graph:

```sh
codeweave worktree-check --start ./feature --index-root ./main
```

A mismatch means **different working-tree roots, same Git common directory**. The commit can be identical. A null result does not say that the graph includes the files or is up to date. Conventional linked worktrees and the default nested submodule layout are recognized; incomplete, unsupported or forged pointers are not followed. An external main repository must be identifiable under the explicit roots or their ancestors. No Git process is started.

To annotate reads by one **local stdio** agent, opt in at startup:

```sh
codeweave --db graph.sqlite --repo main serve --mcp --tools all \
  --project-root ./main --worktree-start ./feature
```

The normal result still comes from the archive. For a confirmed mismatch, its JSON includes `worktreeNotice` with both operator-selected paths. If this repository is republished from a different checkout, the scoped read refuses it. Stop and start stdio with the newly intended checkout and archive. Other repo IDs and global listings do not carry the notice. This option is absent from HTTP and does not discover, update or switch an index.
