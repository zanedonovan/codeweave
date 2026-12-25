## ADDED Requirements

### Requirement: Explicit confined Antigravity profile reconciliation

On supported Unix, the CLI SHALL provide dry-run-first Antigravity install-profile and uninstall-profile commands rooted at an explicit directory. Both fixed locations SHALL be prevalidated; only the exact managed Codeweave launch descriptor MAY be written or removed. Apply SHALL preserve unrelated values, enforce held-file and marker authority, and report actual per-file outcomes without claiming cross-file atomicity.

#### Scenario: Explicit migration to preferred config
- **WHEN** an operator selects a profile with a matching managed legacy entry and an existing unified parent preferred by the marker or unified file
- **THEN** preview describes both locations without writes, and explicit apply confirms or installs the preferred exact entry before removing its nonpreferred matching copy; foreign servers and sibling fields survive.

#### Scenario: Remove an exact half-migrated installation
- **WHEN** matching managed entries exist in both fixed locations or only one
- **THEN** preview and apply reconcile only those exact entries, without creating an absent location, executing a launcher, altering approvals, or changing any foreign SpannerCG entry.

#### Scenario: Preflight conflict and absent directory
- **WHEN** either config or marker is invalid, an ownership conflict or duplicate configuration key is detected, a symlink/multiply-linked file or unsafe parent occurs, or installation requires a missing preferred parent
- **THEN** the operation fails closed before config writes, does not create missing directories, and reports only bounded nonsecret location/status information.

#### Scenario: Changed observation and partial apply
- **WHEN** an observed file, parent, marker or ownership changes or a later independent file commit fails after an earlier commit
- **THEN** the CLI refuses remaining stale writes, preserves any completed file commit, returns a nonzero machine-readable result distinguishing succeeded, failed and notAttempted locations, and allows a fresh invocation to reconcile a still-owned partial state.
