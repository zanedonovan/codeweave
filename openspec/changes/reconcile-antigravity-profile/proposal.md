## Why

Antigravity profile discovery already reports both legacy and unified config locations, but installation and removal operate on one explicit target at a time. An agent cannot safely reconcile a migrated or half-migrated profile using a single operation.

## What Changes

- Add `install-profile` and `uninstall-profile --client antigravity --profile-root DIR [--apply]`, dry-run by default.
- Plan both exact profile files together. Install the matching Codeweave entry in the preferred location before removing its nonpreferred copy; uninstall removes only exact matching copies from both.
- Report each location and outcome without exposing config values. Refuse ambiguous ownership or invalid paths before writing and report any partial apply truthfully.

## Capabilities

- cli-mcp: explicit, confined Antigravity profile reconciliation.

## Impact

Unix-only explicit Antigravity profile commands. No implicit HOME, directory creation, general provider migration, legacy SpannerCG ownership claim, launcher execution, approval change, or change to existing discovery/explicit-file commands.
