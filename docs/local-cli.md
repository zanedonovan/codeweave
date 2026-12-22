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
- **Affected:** normalizes repo-relative, `./`, separator variants, and absolute paths below the selected checkout. Changed paths are identifiers: a file may already have been deleted. Foreign absolute paths, parent traversal and ambiguous checkouts are rejected. No target file is opened for impact analysis.

The private checkout binding is not emitted by `status`, shared through MCP, or inherited by an `index-commit` snapshot. Older databases, copies of a project at a different location, and snapshots replaced by another producer need a working-tree `sync` before using this profile. A read by MCP (even with a configured `projectPath`), HTTP, or native JSON reads only the stored index; `-p` is not a switch for those services to read local source. `--store-source` is still off by default.

This model assumes a trusted local index writer and database: an attacker who can rewrite the SQLite database can forge its evidence. A successful verified-checkout result means the bytes displayed matched the file hash at the pinned SQLite read revision. It does not mean every file is up to date, or that a native/MCP read will inspect the worktree.
