## Why
A supervised checkout is not an authorization to publish or serve an entirely different archive that an operator restores at its configured path. An explicit local reader, unlike the serving daemon, may choose to switch archives after verifying the replacement.

## What Changes
Bind daemon writer and authenticated HTTP query access to the initially approved archive and lease. Provide a bounded, explicit read-only SDK refresh. Verify real POSIX replacement and restart behavior; do not implement a PID-reaping protocol or claim Node WAL valve parity.

## Capabilities
### Modified Capabilities
- graph-storage: identity-bound archive operations on supported Unix hosts.
