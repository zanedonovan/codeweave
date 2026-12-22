# Codeweave plugin

Provides one read-only MCP connection and a code-navigation skill. The host launches `codeweave serve --mcp`; no package is downloaded at startup. Make the native executable available on PATH and set `SPANNERCG_DB` to an absolute, indexed database before launching the client. A remote checkout is not required when using the separately configured MCP bridge.

For installation and removal in Pi, Codex or Antigravity, see `docs/clients.md` in the source checkout. The Pi-specific package lives in [pi/](pi/README.md).
