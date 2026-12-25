## Why

Indexed line locations can become stale while a developer edits a checkout. An agent should be able to distinguish a sampled current match from archived evidence without obtaining a new source-read grant.

## What Changes

- Add explicit Unix local stdio `--source-freshness` for the operator-selected archive, repository and checkout.
- Include bounded per-file digest observations in node and explore; withhold archived bodies on known drift or absence, retain indexed coordinates with a caveat.
- Preserve all default, remote and cross-repository query authority. No arbitrary live text or watcher is introduced.

## Capabilities

- Modified: `cli-mcp`
