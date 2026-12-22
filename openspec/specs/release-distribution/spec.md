# Release and Homebrew distribution

## Purpose
Make binary and Homebrew distribution repeatable on the supported desktop/server platforms while preventing preliminary results from becoming a stable public release.

## Requirements

### Requirement: Native candidate qualification
A release candidate SHALL qualify macOS and Linux on arm64 and x86_64 using native builds and Homebrew tests tied to the same candidate revision. Verifying an archive or parsing a formula alone MUST NOT be described as a successful native installation.

#### Scenario: A native runner is missing or fails
- **WHEN** any required platform has no successful qualification run
- **THEN** stable readiness remains unconfirmed and the draft gate cannot pass.

### Requirement: Controlled stable promotion
The tap SHALL preserve the source-build HEAD path. Stable formula promotion MUST use a published, non-prerelease tag tied to strict verified candidate evidence, exact assets and digests, and successful native staged-formula checks.

#### Scenario: Assets change
- **WHEN** the asset bytes or candidate identity differ from the approved release receipts
- **THEN** the workflow rejects promotion and does not overwrite the current stable formula.

#### Scenario: Local evaluation
- **WHEN** a developer runs tests or validates OpenSpec
- **THEN** no public tag, release or tap commit is created by that action.
