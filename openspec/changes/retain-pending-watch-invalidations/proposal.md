## Why

A queued wakeup says nothing about which observed edits were included in a successful publication. After a failed sync the daemon may currently wait its full reconciliation period. Retrying too often is also harmful.

## What Changes

Retain bounded, generation-tagged local invalidations across scheduling, in-flight work and errors. Retry recoverable failures without claiming the archive reflects the live tree. Do not change the pinned archive/lease, shared MCP output, or atomic full-repository publication model.
