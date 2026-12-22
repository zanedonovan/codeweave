## ADDED Requirements

### Requirement: Bound oversized WAL recovery to validated writable archives
Writable archive initialization SHALL validate the archive before performing WAL maintenance and MUST never delete or manually truncate the SQLite journal file. Read-only clients MUST NOT initiate checkpoints or adjust writable maintenance settings.

#### Scenario: Oversized WAL from a killed writer
- **WHEN** a writable connection opens a verified oversized WAL database without another reader preventing a checkpoint
- **THEN** committed graph data survives and SQLite reclaims the oversized WAL.

#### Scenario: A different reader holds an old snapshot
- **WHEN** a checkpoint cannot safely fold all frames
- **THEN** the original reader can still see its original snapshot, later readers see the latest committed data, and the checkpoint does not wait on reader locks or claim it recovered space.

#### Scenario: Explicit settings and small files
- **WHEN** a user configures a positive heal threshold or an embedder changes its own connection's checkpoint interval
- **THEN** the effective settings are observable on that connection and an under-threshold WAL does not trigger a recovery checkpoint.
