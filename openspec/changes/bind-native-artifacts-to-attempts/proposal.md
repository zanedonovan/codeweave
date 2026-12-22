## Why
A retried workflow must not consume native artifacts from another attempt, even at the same commit.
## What Changes
Namespace native uploads and every dependent verification/download by run attempt and verify four exact target payloads before merging.
## Capabilities
- Modified: release-distribution
## Impact
CI packaging only; no release or promotion.
