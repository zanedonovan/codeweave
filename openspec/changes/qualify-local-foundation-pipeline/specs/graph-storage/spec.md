## ADDED Requirements

### Requirement: Managed local archive ignore policy
The CLI SHALL create a Git ignore file only for a successfully admitted writer to the fixed default runtime archive. It SHALL preserve every existing custom ignore entry and SHALL NOT create this file for arbitrary external database paths, failed input, or readers.

#### Scenario: An admitted default writer operates in a clean checkout
- **WHEN** a local writer initializes the default runtime archive and no ignore file exists
- **THEN** Git ignores the archive and its SQLite/lock sidecars while the ignore file can be tracked.

#### Scenario: Existing policy or unsafe input
- **WHEN** the default ignore file already exists or the configuration, directory or archive is refused
- **THEN** the CLI never rewrites an existing ignore file or follows its target, and a refused operation cannot install a new policy.

#### Scenario: Reader or external graph
- **WHEN** a reader opens an archive with a missing ignore file or a writer operates on an arbitrary externally named database
- **THEN** neither operation creates or heals a Git ignore file.

### Requirement: Whole local foundation and pipeline comparison
The parity evidence SHALL run the 24 selected pinned original test bodies, recording every original and native result and separating independent controls from literal body results.

#### Scenario: Add, edit and remove in a multi-module checkout
- **WHEN** a real caller indexes, searches and syncs a checkout containing 120 connected TypeScript modules and one entry point
- **THEN** a fresh reader sees the newly published graph while a pinned prior reader keeps its old graph; source bytes are not retained by default.

#### Scenario: A file cannot provide symbols
- **WHEN** a broken or oversized/generated input accompanies ordinary valid source files
- **THEN** the evidence distinguishes tracking an admitted file and zero or partial symbols from an aborted publication; threshold differences between the implementations remain reportable.
