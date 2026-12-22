## ADDED Requirements

### Requirement: Distinguish watcher callbacks from end-to-end capability
Verification SHALL run all fifteen selected original watcher bodies and report raw native outcomes. Native retry behavior that intentionally preserves pending state MUST NOT be credited as upstream permanent disable-and-discard behavior.

#### Scenario: Real scope and recovery
- **WHEN** a file changes, a directory disappears, or a previous attempt is blocked by a real lock or invalid configuration
- **THEN** use actual native publications to check the selected graph revision and distinguish fixture callbacks from OS-delivered notifications and restarts.

#### Scenario: Fail the last write, not the first one
- **WHEN** a temporary SQLite archive rejects insertion of the new origin after graph rows have been prepared
- **THEN** verify old and newly opened read transactions plus a subsequent repaired publication; the unchanged-source watcher corpus SHALL remain a separate measurement.
