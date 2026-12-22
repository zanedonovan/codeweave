## Why
A 90-minute Intel HEAD install timed out while Homebrew was building transitive compiler dependencies. A separate macOS native test-path failure should be independently retestable without paying for the same source dependency build each time.

## What Changes
Retain ordinary HEAD and stable validation on all four standard native hosts. Give Intel HEAD its own bounded longer budget; record which part of the install ran. Provide explicit read-only scoped QA triggers to retry only native binaries or only HEAD Brew. Neither lane qualifies a stable release.

## Capabilities

### Modified Capabilities
- release-distribution: distinguish scoped native QA from complete release evidence.

## Impact
Workflow, qualification evidence, documentation and tests only. No change to Homebrew formula dependencies, licensing, product behavior or published artifacts.
