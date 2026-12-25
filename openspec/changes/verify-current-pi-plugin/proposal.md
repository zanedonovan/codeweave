## Why

Synthetic Pi resource variants demonstrate reload behavior, and the standalone stdio probe demonstrates graph access. Neither alone verifies that the unmodified current plugin is registered and removed by the actual pinned client.

## What Changes

- Add an explicit optional current-assets Pi verification mode alongside the existing A/B mode.
- Require an operator-supplied trusted runtime and four expected hashes; stage only manifest-matching client assets.
- Verify isolated actual registration, fresh resource discovery, removal and the matching independent stdio probe without vendor session activation.
