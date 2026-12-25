# Codeweave

Codeweave builds a local code graph and exposes it to coding agents over read-only MCP. Look up a symbol, follow its callers, or find tests that depend on a changed file. One SQLite database can hold several repositories. No cloud account, API key, or daemon is required.

## Try it

From this checkout, with Rust, a C/C++ toolchain and CMake installed:

```sh
cargo install --locked --path crates/cli
export SPANNERCG_DB="$HOME/.local/share/codeweave/team.sqlite"
codeweave --repo codeweave-core index crates/core
codeweave --repo codeweave-core explore "ReadView"
```

This indexes symbols and relationships, not full file contents. Add `--store-source` to `index` or `sync` if you want verbatim snippets and literal text search. To refresh after an edit, run `codeweave --repo codeweave-core sync crates/core` with the same retention choice.

## Connect your AI coding agent

With `codeweave` on PATH and the database selected above, install **one** local integration:

| Client | From this checkout |
| --- | --- |
| Pi | `pi install "$PWD/plugin/pi"` |
| Antigravity | `agy plugin install ./plugin` |
| Codex | `codex plugin marketplace add .` then `codex plugin add codeweave@codeweave-local` |

Open a new agent session and ask it to trace a known symbol. The default tool is `spannercg_explore`. An indexed edge is evidence, not proof: follow its source and run the relevant tests.

[Install on macOS or Linux](docs/install.md) · [Client setup](docs/clients.md) · [Index and query reference](docs/reference.md) · [Shared MCP service](docs/mcp.md) · [Watcher and daemon](docs/daemon.md) · [Verification](verification/README.md) · [Changelog](CHANGELOG.md)

Independent Rust port of [SpannerCG](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b), with an adapted native parser kernel instead of the Node binding. This is not a Google product and does not use or read Spanner databases. [MIT license](LICENSE).
