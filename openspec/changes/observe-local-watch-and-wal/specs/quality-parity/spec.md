## ADDED Requirements

### Requirement: Compare watcher and SQLite operation bodies without driver impersonation
The parity runner MUST bind 20 original bodies by complete groups and identity against the pinned source, report reference/native assertions separately, distinguish direct storage checks from CLI process tests and preserve expected native driver identity differences.

#### Scenario: Real versus different engine
- **WHEN** the original assertion requires the node-sqlite engine by name
- **THEN** the unchanged native assertion fails and its actual reported native driver is preserved, independently of other correctness results.
