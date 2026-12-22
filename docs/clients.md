# Connect your AI coding agent
[Install Codeweave](install.md), then index a chosen checkout as shown in the [quickstart](../README.md#try-it). Set `SPANNERCG_DB` to its absolute database path and, if useful, `SPANNERCG_REPO` to a default repository. The native executable must be on the client's PATH. GUI-launched clients may not inherit shell variables; the explicit configuration alternative below embeds absolute paths. Install either the plugin or the direct MCP entry, not both.

* **Codex**: from the root, `codex plugin marketplace add .`; on Codex versions supporting it run `codex plugin add codeweave@codeweave-local`, or select Codeweave from **Codeweave local** in the plugin UI. Open a fresh session. The marketplace command registers a source, not a finished install.
* **Antigravity (agy)**: `agy plugin validate ./plugin`, then `agy plugin install ./plugin`; inspect `agy plugin list`. Multi-client files may yield non-fatal validator warnings. If desired use a dedicated directory containing only `.antigravity-plugin`, `mcp_config.json`, and `skills` for strict validation.
* **Pi**: `pi install /absolute/path/to/plugin/pi` or `pi -e /absolute/path/to/plugin/pi/index.js` for one session. Also supports native mcp.json instead of the extension. See [Pi setup](../plugin/pi/README.md).

Ask the client to trace a known symbol and report the graph revision. The tool name intentionally keeps upstream's `spannercg_explore`; the MCP connection name is `codeweave`. Publishing to marketplaces and changing your profile are deliberately not part of a build. See upstream client docs for [Codex](https://developers.openai.com/plugins/build/plugins), [Antigravity](https://antigravity.google/docs/build-plugins/) and [Pi](https://docs.earendil.com/pi/latest/mcp).

## Alternative: manual configuration
`codeweave --db /absolute/graph.sqlite --repo billing install --client codex --target /path/to/config.toml` prints a **dry run**; add `--apply` to change this file. `uninstall` with the same binary/DB/repo/path removes only an exact matching entry. Supported direct config formats: Codex TOML; Pi, Antigravity (alias agy), Claude, Cursor, Gemini, Kiro JSON; OpenCode's distinct JSON local-server tuple. The command modifies one MCP entry, not permissions/rules, registries or any auto-detected profile. Hermes YAML is not rewritten. Existing contradictory entries, duplicate managed keys, malformed config, symlinks and hard-linked targets are rejected. Unlike native client plugins, this fallback uses absolute paths and does not bundle a skill.

For writes, use an existing directory owned by the operator. Edits use a cooperating lock and a same-directory atomic rename; new files are private on Unix and existing file mode is preserved. Unrelated JSON values stay intact, but formatting/key order may change. TOML comments outside the managed entry survive. Conflicting external edits are checked immediately before rename; unrelated tools ignoring the lock can still race. The persistent sibling `.codeweave.lock` avoids a split lock during concurrent edits.

## Inspect a specific client profile

On Unix, use an explicitly chosen absolute, symlink-free profile root (the directory serving as HOME for this client), and the same executable, `--db` and `--repo` that will be used to install. No host scan or client launch occurs:

```sh
codeweave client-list --select codex,antigravity,pi
codeweave --db /absolute/graph.sqlite --repo billing client-profile --client pi --profile-root /absolute/profile
codeweave prepare-client-dir --client pi --profile-root /absolute/profile          # preview only
codeweave prepare-client-dir --client pi --profile-root /absolute/profile --apply # create missing parent directories only
codeweave --db /absolute/graph.sqlite --repo billing install --client pi --target /absolute/profile/.pi/agent/mcp.json --apply
```

Discovery reports the exact path, whether an entry is absent, matching or conflicting/invalid, and a fresh template **without unrelated settings**. For Antigravity it prefers the unified path if the migration marker or unified config exists; it never migrates or deletes old entries. Preparation refuses symlink components, uses private permissions when creating directories and never creates the configuration file. Supply a real path on macOS, where `/tmp` can itself be a symlink. An explicit `install --target` remains a separate action in a trusted configuration directory; it does not create missing parents. For portable preview-only snippets, the existing `client-config --client codex --all-tools` is unchanged.

## Remove a plugin

Use `pi remove /absolute/path/to/plugin/pi`, `agy plugin uninstall codeweave`, or `codex plugin remove codeweave@codeweave-local`. Removing the Codex marketplace itself is a separate action. These client commands remove the integration, not the database. [Native client smoke tests](../verification/clients/linux.json) record the exact tested versions and checks; no LLM inference or account login is part of that test.
