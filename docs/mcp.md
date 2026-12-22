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
