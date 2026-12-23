## ADDED Requirements

### Requirement: Bounded local root preflight
Local checkout indexing commands SHALL fail before scanning a filesystem root, home or an ancestor of home, a designated private home subtree, or a protected system directory. This check SHALL NOT dereference arbitrary indexed file paths or publish canonical local paths to remote clients.

#### Scenario: Explicit project versus implicit account
- **WHEN** a process selects a private subtree or the parent of its disposable home instead of an ordinary project
- **THEN** the CLI refuses that root; a similarly prefixed sibling and an ordinary project beneath home remain eligible.

### Requirement: Source-evidenced test candidates
The affected-test heuristic SHALL distinguish conventional JVM/Kotlin/Swift test names and source sets from incidental lowercase substrings and from generic demo directories.

#### Scenario: Affected test names
- **WHEN** a selected source path is a Kotlin test source set, a Swift test file, or a production file named manifest.kt
- **THEN** the test paths are candidates but the production file is not. A demo folder alone SHALL NOT make a file an affected test.

### Requirement: Archive-only source and scanner proof
Archived node reads without explicit checkout authorization SHALL use only the selected published revision's permitted source. Corpus selection SHALL NOT follow a discovered symlink to add its target.

#### Scenario: Unretained data and changed checkout
- **WHEN** the archive had no retained source, or the user's file has changed since indexing
- **THEN** an archive-only query cannot supply the live bytes. A broken or cyclic symlink does not multiply indexed paths.
