## Why

Ordinary install and uninstall should not have weaker filesystem ownership rules than explicit refresh. An Antigravity migration may leave a second configured path that single-path discovery does not show.

## What Changes

On supported Unix use one held-parent, regular same-user/size/mode/group/extended-attribute checked transaction for explicitly selected client config files. Create new file with no-replace semantics only when installing to an existing directory. Dry runs, matching installs and absent removals do not create sidecars. Do not follow symlink ancestors; keep existing cooperating writer lock and recheck identity. No transactional CAS guarantee against noncooperating last-instruction races. Changes to ordinary JSON may reserialize siblings; preserve values, not whitespace. Expose both fixed Antigravity locations/status with no settings values or cross-file writes. No change to project detach/census.

## Capabilities

- Modified: cli-mcp

## Impact

Local client or release workflow only; no remote deployment or telemetry.
