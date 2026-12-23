# MCP selectors and text limits

Use `tools/list` for the actual permissioned surface. An unbound service accepts a published repository ID, not a path to a checkout. An explicitly configured `--repo ID serve --mcp --project-root ROOT` may accept `projectPath` as an optional alias for **that** repository. A descendant (even if it does not exist) is still just an alias, not a nested-repository open. HTTP has no path alias. A configured default is not an ACL; separate archives and bearer tokens isolate trust domains.

For general text arguments the runtime cap is **4096 UTF-8 bytes**, not 4096 characters. The schema's character maximum is a necessary upper bound; the description states the byte bound. Text must be nonblank except that an empty `files.path` explicitly means the repository root. Unknown argument names are not reflected. Malformed arguments return JSON-RPC `-32602`; a correctly shaped request for an unavailable graph or unbound checkout is refused as a tool execution error. An absent graph is not created by a reader.

## Scope of the evidence

At the pinned upstream revision on Linux, [23 complete unchanged original Vitest bodies](original-observed.json) have 56 static expectation sites and 58 executed reference assertions. Original: **23/23**. Native: **5/23**, the same five source identities as the [prior snapshot](original-prior.json). The rest are differences, not skips: e.g. original returns tool results for overlong strings or requires a checkout path; native preserves protocol validation, optional explicit repository selection, and does not search the filesystem. Native rmcp explicitly returning `isError: false` on success does **not** equal an absent property in a literal Vitest expectation. A failure before the first assertion is recorded as such. The direct original process cases send their frames verbatim, without a test-injected initialized notification; the reference-only setup and any accepted out-of-order call are not a claim about a conforming session.

The [42 independent live controls](public-observed.json) run a valid rmcp session over stdio and the official Rust client bridge over authenticated loopback HTTP. They exercise missing/empty/single/two-repo archives, explicit read scope and shared revision, wrong or unbound selectors, real type aliases, multibyte inclusive boundary and value-free refusal, denial of an unlisted tool, non-retained source and harmless dry-run. The [same runner on the old binary](public-prior.json) passed **26/42**. No permission grants, client config writes or live checkout reads were added. Local `uninit PATH` is a dry-run by default; its public root check rejects a regular file. A separate production `detach` test reaches the OS read on a nondirectory parent and verifies ENOTDIR is not treated as an absent config. No current user profile is used.

Three [compiling, killed mutations](mutations.json) separately invert schema availability, measure Unicode scalars instead of bytes, or reflect unknown keys. These are selected diagnostics, not release certification. For a fresh native run:

```sh
cargo build --locked -p spannercg --bin codeweave
python3 -B verification/mcp_scope/original.py /path/to/built-pinned-upstream target/debug/codeweave /tmp/mcp-raw.json
python3 -B verification/mcp_scope/public.py target/debug/codeweave /tmp/mcp-live.json
cargo test --locked -p spannercg --lib
python3 -B verification/mcp_scope/mutate.py HEAD target/debug /tmp/mcp-mutants.json
```

The mutation driver consumes this debug build's actual dependency identities and compiles the chosen catalog and its own tests in a private temp directory. The raw runner needs the pinned upstream's genuine Node/Vitest build, including `dist/bin/codegraph.js`. An explicit bounded tool grant is used identically in both raw lanes; the default single-tool surface is checked separately.
