# MCP transports and trust boundaries

The official [Rust MCP SDK](https://github.com/modelcontextprotocol/rust-sdk) (rmcp 3.16.0) owns framing, negotiation, discovery, cancellation notifications and Streamable HTTP. Codeweave provides the graph handlers, authorization and budgets.

| Client | Entry point |
| --- | --- |
| Local stdio | `codeweave --db /abs/team.db --repo org/app serve --mcp` |
| Team HTTP | `codeweave --db /abs/team.db http --listen 127.0.0.1:7317 --token-file /private/reader.token` |
| Stdio client, team database | `codeweave connect --url http://127.0.0.1:7317/mcp --token-file /private/reader.token` |

Generate a private token with `(umask 077; openssl rand -hex 32 > reader.token)`. Access a remote listener through SSH forwarding or a TLS reverse proxy. The proxy must forward a loopback Host to the backend. The bridge verifies TLS, does not use proxy environment variables, and refuses HTTP redirects. Plaintext HTTP is limited to loopback IPs. The optional `--dashboard` at `/dashboard` also requires authentication. The bearer allows reading **the entire database**: use separate databases, processes and tokens for separate teams. A default repository is not an ACL. Never publish source to a broader audience than intended.

Both HTTP paths require bearer authentication. POST with `Content-Type: application/json` and `Accept: application/json, text/event-stream`. `/mcp` prefers JSON; `/mcp/sse` always uses an SSE stream for responses. These are stateless encodings of the same tools, not a legacy SSE event listener. No server-assigned sessions, replay, subscription feed or OAuth. Legacy clients negotiate `initialize`; MCP 2026-07-28 uses `server/discover` and per-request metadata. Use an SDK client, not a handwritten loop that assumes every protocol version starts with initialize.

Only `spannercg_explore` is enabled by default. Use `--tools all` or comma-separated names to expose `explore,search,node,callers,callees,impact,files,status,list_repos`. The same allowlist gates listing and calls. Source snippets require explicit publication with `--store-source`. HTTP tools only read the configured snapshot, never a path supplied by a client.

A request body is limited to 64 KiB, serialized graph output to 2 MiB, and the graph reader pool to eight jobs. The bridge bounds JSON bodies and SSE events to 3 MiB on the wire. Cancellation marks that request's SQLite progress callback; an already-running bounded Rust operation may finish after a client disconnects. Its worker slot remains occupied until it really exits.

### Optional local graph navigation

For an explicitly selected local database and repository only:

```sh
codeweave --db graph.sqlite --repo demo serve --mcp --local-navigation
```

This appends `spannercg_navigate_index` to the chosen local catalog. It is not
enabled by `--tools all` alone. Supply the exact published revision as
`atRevision` and a typed request, for example:

```json
{"atRevision":"REV","request":{"operation":"dependents","path":"src/a.ts"}}
```

Use the revision returned by the selected index. The fifteen operations cover
BFS, DFS, paths, hierarchy, call graph, usages, context, ancestors, children,
dependencies, dependents, cycles, unreferenced symbols, metrics and interfaceFamily. See the
[local query reference](reference.md#repository-local-graph-inspection) for
static-evidence limits. The grant does not apply to HTTP, connect, worktree
attribution, retained source or an alternate repository.

For an indexed bodyless TypeScript interface method, use its exact `ts-interface-method:…` node ID:

```json
{"atRevision":"REV","request":{"operation":"interfaceFamily","id":"ts-interface-method:…"}}
```

This returns direct, same-file recorded `implements` declarations and at most eight
class/member samples. Counts are distinct admitted indexed class IDs; cross-file
and unqualified incoming sources are reported separately. An indexed same-name
member is not a verified implementation, type-compatible overload or runtime target.
No code bodies are read and no call edges are inferred.

Set `includeDirectNamedEsm: true` explicitly in the request to also admit
qualified direct relative single named imports, including statement-level type
imports and aliases. The reader matches an internal indexed import-signature
fact, raw binding/module/implements sites and existing exact graph edges; it
never opens source files or returns the import text. Re-exports, namespace or
multi-binding imports, ambiguous indexed module paths, compiler-owned inputs
and other unqualified cross-file sources remain omitted. A bounded count and
sample of recorded graph relations is not an authoritative compiler or runtime
interface-family census.

### Optional local validation-result compatibility

To return normal tool argument mistakes as MCP tool errors instead of protocol
invalid-params errors in an explicitly configured local stdio session:

```sh
codeweave --db graph.sqlite --repo demo serve --mcp --tool-validation-result
```

This default-off flag applies only after the configured catalog authorizes an
ordinary tool. The same application validator rejects invalid fields, types and
bounds; its diagnostic is returned with `isError: true` before graph or worker
access. The agent can fix its arguments and retry. Unknown or disabled tools,
separately granted navigation, malformed frames, authority, cancellation and
remote HTTP/connect behavior are not changed. The flag is not an implicit
client-install or discovery setting.

### Optional bounded read queue

By default, an occupied read pool returns its existing busy response immediately. For short bursts from concurrent agents, add `--queue-reads` to `serve --mcp`, `http`, or `connect`. Each configured admission stage permits up to eight pending requests and waits up to one second for an existing active slot. The eight active operation limit, body size/deadline, token/Origin checks and tool allowlist are unchanged. The HTTP ingress and graph stages are separate; the one-second limit is per stage, not a total request deadline. Pending HTTP bodies are not read by the application until admitted. Cancelled or dropped waiters release their waiting capacity; running blocking graph work retains its active slot until it exits. Excess or expired waiters receive the existing retryable busy/error response, with no automatic retry.

### Abandoned stdio startup

On Unix, `serve --mcp` and `connect` bound the wait for initial input on inherited FIFOs and connected Unix-domain stream sockets, including the socketpair used by Node launchers. Set `SPANNERCG_STARTUP_HANDSHAKE_TIMEOUT_MS` to 1–8 ASCII digits up to 86,400,000 milliseconds (default 900,000, or 15 minutes). `0` disables the guard. Malformed values fail on eligible descriptors; other streams are unchanged.

This limits no-input startup only: the first available byte admits the process, but the SDK still owns parsing and negotiation. EOF and protocol errors retain SDK behavior. The bridge validates the URL and credential first, then waits for local input or EOF readiness before opening a remote connection. An open idle input reaches the deadline without any remote connection; EOF preserves the existing SDK path. HTTP listeners, active sessions, and writer/watch lifecycles are unchanged.

### Optional upstream discovery

The default Codeweave catalog is deterministic: an explicit allowlist lists exactly those tools, even on tiny projects. To approximate the pinned upstream discovery behavior, pass `--upstream-surface` to `serve` or `http`. For an explicitly granted local agent checkout, combining it with `--checkout-source` also defaults to the existing Markdown renderer unless a JSON format is selected; this does not add source or tool permissions. If a default repository has fewer than 500 files, discovery lists only the configured intersection with explore, search, node and list_repos. This is a listing hint, not a permission rule: an explicitly allowed but hidden tool remains callable by name, and a disabled tool is always denied. The explore description recommends 1–5 calls according to upstream file-count tiers (500, 5,000, 15,000 and 25,000). On shared HTTP, enabling this option without an explicit allowlist also permits registry discovery (list_repos) **in that DB's trust domain only**. Use an explicit allowlist to override that default. A shared server without a default repo does not guess another repository's size.

### Reading an explore result

For a field bag such as `profileInfo quotaInfo billingMethod`, explore can return published declarations such as `getProfileInfoV2` even if no symbol is named exactly `profileInfo`. This supplementary lookup checks at most 16 normalized words against up to 12 segments per declaration; too-broad matches are dropped and marked truncated. `nameSegment` describes lexical evidence, not a graph relationship or execution. A path-only hit cannot qualify for that evidence. Explicit query filters never fall through to a less restricted lookup. Code is returned only under the existing retention rules.

`entryEvidence` identifies the retained lexical hits. A deliberately spelled identifier or distinct matching name terms can yield `confidence: "high"`; ordinary word matches alone yield `"low"` with a refinement hint. This describes the search match, not runtime behavior or completeness. Project-name down-weighting uses the repository ID and any published root manifests, never the reader's checkout.

When three uniquely named callables form one materialized two-link path, `adaptiveSpineSites` gives the indexed call sites. In a verified type family, off-path interchangeable bodies may be represented by `code.presentation: "signatures"`; `"focused"` retains a named base method. Set `SPANNERCG_ADAPTIVE_EXPLORE=0` on the serving process for ordinary bounded snippets. Ambiguity, insufficient evidence, absent source or output limits can leave the ordinary view unchanged. Raw source retention and the output byte ceiling are unchanged.

### Symbol uses (CLI and optional dashboard)

`codeweave --db graph.sqlite --repo app symbol-uses dictFind` shows lines containing that spelling in its definition files and graph-related source files. Identifier matching respects ASCII word boundaries; other symbol spellings are literal. A comment or string may match. Results are not a list of proven calls or an exhaustive scan. Ambiguous definitions are listed, not collapsed to a single target. An unambiguous ASCII case variant is allowed, but a different spelling is never guessed.

Use `--offset 10 --at-revision REV` to continue a stable page. Use `--suggest` for names or `--file src/dict.c` for retained viewer text. Only ordinary navigable, explicitly retained source is returned; protected configuration values remain withheld. The raw `code-search` command is unchanged. Up to 40 candidate files, 400 incoming sites, 256 KiB per searched file, 4 MiB scanned overall, ten files per page and four compact blocks per file. Truncation flags and per-file dispositions explain incomplete results; the viewer is limited to 32 KiB.

With `http --dashboard`, use the **Symbol uses** mode or request `/dashboard?mode=uses&format=json&repo=app&q=dictFind` with the existing reader credential; optionally add `offset` and `revision`. This is not a new MCP tool or a broader permission.

### Local task context

```sh
codeweave --db graph.sqlite --repo billing context PaymentService --depth 2
codeweave --db graph.sqlite --repo billing context 'Checkout bug' --description 'Cart total is wrong' --markdown
```

`context` returns the query, repository and revision, ranked entry points, related nodes, and the static edges still connecting them. Every hop stays inside the selected repository. It uses the same ranker as explore; an entry point is not evidence that the program executed it. Use `--no-code` to omit snippets. Otherwise they require explicitly retained, displayable source and carry indexed path and line numbers. Configuration values, files larger than 256 KiB and unretained content are not read from the checkout.

Limits: at most 32 nodes, two hops, eight code blocks and 4,096 UTF‑8 bytes per block. The structured result is capped at 25,000 compact JSON bytes; pretty printing or Markdown is a different representation. The CLI invocation alone does not grant MCP access.

To expose the same typed context to a local agent, opt in explicitly:

```sh
codeweave --db graph.sqlite --repo billing serve --mcp --task-context
```

This appends `spannercg_task_context` to the chosen local catalog. Supply the
exact current published `atRevision` (for example from an ordinary explore or
status result), `query` text, and optional existing context bounds:

```json
{"atRevision":"REV","query":"Checkout bug: Cart total is wrong","depth":2,"maxNodes":24,"maxCodeBlocks":3,"maxCodeBlockSize":2000,"includeCode":true}
```

MCP returns the same bounded JSON as the CLI or Store task-context projection
(defaults: 24 nodes, depth 1, three code blocks, 2,000 bytes per block; maximum
32 nodes, depth 2, eight blocks, 4,096 bytes per block and a 25,000-byte JSON
result). It refuses stale or unpublished revisions and caller-provided repo
or path selectors. It never uses live checkout source, even alongside the
ordinary node/explore source-freshness profile. `--tools all`, default local
serving, HTTP/connect and the separate local-navigation grant do not enable
it. To suppress retained bodies, use `includeCode: false`.

### Separately granted verified checkout task context (Unix)

```sh
codeweave --db graph.sqlite --repo billing serve --mcp \
  --project-root /absolute/checkout --checkout-task-context
```

This independently appends `spannercg_task_context_checkout`, with exactly the
same arguments and revision requirement as `spannercg_task_context`. The
tool name is the explicit checkout-only source selection; callers cannot
select a repository, path or source mode. It is not enabled by `--tools all`,
`--task-context` or the separate node/Explore `--checkout-source` grant.
Operators may grant ordinary archive-only task context as well.

The checkout must be the physical root bound to the selected published
repository. The grant holds that root and read-only archive readers; each
request checks the checkout and exact requested revision in one read view.
Only ranked indexed displayable spans may read digest-matched samples from
that root: at most eight attempted 256 KiB files per request, and the same
context limits and 25,000-byte compact JSON result. Matched bodies have
`origin: "verifiedCheckout"`. Drifted, absent, protected and oversized
bodies have no code and never fall back to retained source. Identity
replacement or unsafe access refuses the request. This is a sampled indexed
digest observation, not a whole-checkout freshness guarantee. No source is
stored. Default context, ordinary tool grants and remote/shared serving
remain unchanged. Use `includeCode: false` for source-free context.

### Optional indexed Markdown responses

```sh
codeweave --db graph.sqlite --repo app serve --mcp --response-format markdown
codeweave --db graph.sqlite --repo app http --listen 127.0.0.1:7317 --token-file reader.token --response-format markdown
```

The operator may choose Markdown for `node`, `explore` and indexed traversal. With local stdio only, combining the explicit `--checkout-source` and `--upstream-surface` options selects Markdown by default; `--response-format json` (or `--json` without an explicit format) keeps the structured response. Either option on its own still defaults to JSON. Other tools return JSON; ordinary `serve` and `http`, source grants, authentication, and the foreground daemon's default output are unchanged. The official MCP response contains the real indexed text rather than a new tool or a live checkout read. Explicit file-source retention and protected configuration rules still apply. An authorized local worktree mismatch notice remains visible, and watcher metadata remains separate. See [explore](explore.md#optional-markdown) for limits and line numbering.

### Optional verified local checkout source

```sh
codeweave --db graph.sqlite --repo demo serve --mcp --tools all \
  --project-root /absolute/checkout --checkout-source
```

This separate opt-in Unix stdio profile permits node and Explore to display verified,
digest-matched samples from the one configured checkout, even without indexed source
retention. The current published read view and checkout identity must agree. Only
selected primary bodies are sampled, at most four distinct attempted files of 256 KiB
each per request, within the ordinary file/window and Explore result budgets. Samples
are labelled `verifiedCheckout` and use indexed-digest coordinates. Drift, absence,
oversize, unsafe access, ambiguity and protected configuration never fall back to
archived bodies in this explicit projection. Symbol-only and no-code requests make
no checkout reads; for a symbol body, request `includeCode: true`. No source is stored. The ordinary task-context MCP remains archive-only; its separately granted checkout counterpart is described above.
Explore can report bounded dynamic syntax observations from an already displayed,
complete matched primary callable, with the verified checkout origin and indexed
revision. It does not read additional files, infer targets or use retained source
when a matched body is unavailable. Any named lexical matches are not resolved
targets. If the optional group exceeds the response budget it is omitted.
Node and Explore reject a request
`projectPath` before any lexical alias selection, including foreign repository requests.
A foreign repo ID alone uses ordinary archive-only navigation. The configured held
checkout must still match its visible root before and after the operation.
This grant does not alter default tools, HTTP or connect, or imply whole-checkout freshness. It conflicts with the metadata-only source-freshness and
worktree modes.

### Optional local source freshness

```sh
codeweave --db graph.sqlite --repo demo serve --mcp --tools all \
  --project-root /absolute/checkout --source-freshness
```

This Unix local-stdio-only profile checks the actual digest of up to four
distinct primary-repository files returned by node or explore (at most four
MiB each). The operator-selected checkout is held and must be bound to the
indexed repository at the same revision. The check is per result, not a
whole-checkout freshness guarantee; an edit after the sample can invalidate
it. JSON includes `sourceFreshness` with that revision, sampled paths and
`matched`, `drifted`, `absent` or `notInspected` verdicts. Additional eligible
files are counted as omitted. Markdown labels the sampled files and warns
that indexed lines may be shifted. Known drift or absence omits retained
bodies; all remaining source and positions refer to the archived revision.
Even a matched file does not grant live text or waive source retention.
Protected/unsafe/over-budget files remain uninspected, and an unbound
checkout refuses the query. If the diagnostic exceeds the explore output
budget, narrow the query. Other repositories, default serving, HTTP,
connect, catalog authorization and caller-supplied paths are unchanged.
This profile is separate from local worktree attribution and graph navigation.

### Explicit multi-repository aliases (local stdio)

For one existing archive containing several indexed repositories, configure exact lexical aliases when launching local MCP, with no default repository required:

```sh
codeweave --db /abs/graph.sqlite serve --mcp --tools all \
  --project-alias /workspace/billing=billing \
  --project-alias /workspace/admin=admin
```

An ordinary authorized tool may select `projectPath: "/workspace/billing"`; the result is the published `billing` revision. Supplying `repo` too is allowed only if it matches the alias. Ordinary `repo` selectors remain available. Aliases never open a checkout, do not imply workspace freshness, and cannot make unretained text available. The archive target must be published at startup and when queried. The exact path spelling is required: child paths and parent directories are not aliases. Paths use Unix absolute lexical syntax (no root-only, empty, dot or parent components, backslashes or controls). At most 32 aliases (4096 UTF-8 bytes per path, 32 KiB total arguments) are accepted; duplicate or overlapping paths are refused. The final `=` separates the path and repository ID. There is no auto-discovery, no path listing or remote alias configuration. This mode cannot be combined with the separately configured `--project-root` and its worktree/source-freshness profiles. The separate local navigation/task-context tools still require explicit repository and exact revision selection and never accept `projectPath`.

### Optional success-field spelling (local stdio)

For clients that expect the upstream success result to omit `isError`, add `--omit-success-is-error` to the local `serve --mcp` command. The [MCP schema](https://modelcontextprotocol.io/specification/2025-11-25/schema#calltoolresult) treats an omitted `isError` as false. Only successful ordinary or separately granted local tool results omit this field; every other result field is unchanged. Tool-level errors remain `isError: true`, protocol errors remain protocol errors, and `--tool-validation-result` retains its independent behavior. The default still sends `isError: false` on success. HTTP, daemon and connect do not support this option. This is a result-shape compatibility setting, not a way to turn an inaccessible project or a failed query into success.
