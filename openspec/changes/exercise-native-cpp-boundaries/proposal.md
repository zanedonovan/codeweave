## Why
Verified member resolution does not establish source-extraction parity. Pinned upstream includes complete C++ extraction and declaration-preprocessing suites not yet exercised as whole tests against the native library.
## What Changes
Predeclare eight groups (38 original tests) for independent reference/native replay; add parser/preparer positive and negative boundaries. Repair only measured, source-supported behavior.
## Capabilities
### Modified Capabilities
- `quality-parity`: expose exact inputs, byte-identical tests, indexed file versus raw-library evidence, and measured line/branch denominators.
## Impact
The native extractor, its existing test executables and a read-only verification harness. No cloud dependency, source execution or token-performance claims.
