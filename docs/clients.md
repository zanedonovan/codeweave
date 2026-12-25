# Connect your AI coding agent
[Install Codeweave](install.md), then index a chosen checkout as shown in the [quickstart](../README.md#try-it). Set `SPANNERCG_DB` to its absolute database path and, if useful, `SPANNERCG_REPO` to a default repository. The native executable must be on the client's PATH. GUI-launched clients may not inherit shell variables; the explicit configuration alternative below embeds absolute paths. Install either the plugin or the direct MCP entry, not both. With a matching new Homebrew HEAD or separately promoted stable install, the asset root is `$(brew --prefix zanedonovan/codeweave/codeweave)/share/codeweave`; use that as the root in the commands below (instead of the source checkout) when `packaging/client-assets.txt` is present. These installed files are inert, not registered plugins. Other documentation linked from this page is not necessarily installed; refer to the matching source checkout or web documentation.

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

### Refresh a moved executable without reinstalling

For an **existing** Codex, Antigravity or Pi entry, preview the planned edit against an explicit absolute config path (substitute your actual paths and previous command). Use the same DB and repo options as when it was installed.

```sh
codeweave --db /abs/graph.sqlite --repo my-project refresh-client \
  --client codex --target /abs/home/.codex/config.toml \
  --from-executable /abs/previous/bin/codeweave
```

Add `--apply` to replace only the already-installed command with the current executable. The previous binary need not exist; it is never run. A missing install or already-current entry is unchanged. Wrong DB/repo/args, extra fields, duplicate keys, symlinks, multiply-linked files and non-ordinary configs are refused. There is no sweep of other profiles, no instructions/approval update and no sign-in. An apply that changes a file uses the usual persistent cooperating lock sidecar; no-op/dry-run does not create one.

The atomic replacement is intended for ordinary same-user local config files on Unix. It checks the original directory, inode and contents and retains the POSIX mode and group. Linux/macOS refuse visible extended attributes; this is **not** a guarantee about every platform ACL, backup or third-party concurrent editor. For files with special metadata use your own editor. Use a real absolute parent path on macOS, where `/tmp` is typically a symlink.

On macOS/Linux ordinary `install`, `uninstall` and `refresh-client` use the selected real directory and refuse symlink ancestors, changed file identity, non-regular or multiply linked files, foreign owners, special mode bits, or visible extended attributes. Use the physical path (not a symlink alias). Creating a new config requires an existing parent directory and never replaces an intervening creator. A dry run or removal of an absent entry writes nothing, including no lock. A successful edit can leave its cooperating lock file. Ordinary JSON edits preserve sibling values but may reformat JSON. This isn't a transaction against uncooperative concurrent writers.

`client-profile --client agy --profile-root /absolute/test-home` reports both fixed legacy and unified config paths with `exists`, `preferred` and `entryState` (exact matching launch, absent, or conflict/invalid). It does not show third-party settings or execute, copy, migrate, or remove either entry. Select one target explicitly for any edit.

The direct `refresh-client` command changes one existing MCP launcher entry only. It does not update installed plugin resources, a vendor marketplace/cache, or the database. Homebrew installs the binary and new HEAD and generated stable formulas also stage matching inert plugin files; use those assets or a version-matched plugin checkout with the client’s own documented install/remove mechanism. A [separate isolated Linux check](../verification/confined_clients/codex-observed.json) exercised Codex’s own remove/reinstall with two synthetic plugin versions. Changing the local source alone did not change the installed A cache; reinstall gave B a new versioned cache. Its cached MCP launcher was exercised separately over stdio. This does not verify in-session reload, automatic marketplace/Brew updates, or an Antigravity/Pi version upgrade.

### Observed client checks

- Pi 1.11.0: an isolated Linux test of the matching client assets at `1ab27bb` installed, listed and loaded the local extension with Pi's own resource loader. Its discovered stdio descriptor exercised the real graph, and removal was confirmed by a fresh load. Network connections were denied; no login or model call was made. This is not a vendor-client update or full model session test.
- Codex 0.172.0-alpha.2: an isolated discovery test returned the actual MCP tool and the Codeweave process drained. The strict offline process-lifecycle check did not pass: the client independently attempted to refresh its bundled marketplace. The [pinned marketplace policy implementation](https://github.com/openai/codex/blob/rust-v0.172.0-alpha.2/codex-rs/core-plugins/src/marketplace_policy.rs) supports administrator-managed restrictions; no independent user-level toggle preserving local plugins was established. No system policy was modified.
- Antigravity: the earlier client validation and installation evidence is historical. No fresh native Antigravity session was exercised at this revision.
