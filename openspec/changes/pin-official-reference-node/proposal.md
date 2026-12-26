## Why

Runtime replays fail closed on GitHub Actions because the earlier local Node executable is not the official Linux x64 distribution selected by setup-node, despite reporting the same version.

## What Changes

- Qualify the exact official Node.js v24.24.0 Linux x64 archive and pin its extracted executable; the previous local executable is not interchangeable.
- Keep package, complete dependency inventory, build outputs, evidence custody and release gates independent and strict.
- Retain the observed runtime digest on rejected attempts to make the failure actionable without relaxing validation.

## Impact

Reference QA only; no native product dependency on Node.js and no new raw parity credit until a complete current replay is accepted.
