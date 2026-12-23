## Why

A daemon serves an immutable indexed snapshot, while its watcher may have pending work, an in-flight publication or a retry. The client cannot distinguish these observations from a quiet watcher without checking a separate process.

## What Changes

Attach bounded, counts-only watcher observations to successful MCP replies for the explicitly watched repository. Verify qualification behavior on a genuine historical archive with virtual-site records but no publication certificate.

## Capabilities

### Modified Capabilities
- cli-mcp: expose bounded observer state without granting access to live source or changing the tool inventory.

## Impact

No new default tool, checkout access, automatic sync, source-retention change or output text enlargement. Metadata is an observation, never proof of freshness.
