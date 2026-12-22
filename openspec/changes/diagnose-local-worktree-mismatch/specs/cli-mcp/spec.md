## ADDED Requirements

### Requirement: Local topology diagnostics without implicit graph selection
The CLI SHALL report a borrowed-worktree observation only for different validated working-tree roots with the same Git common directory and a supplied index root that is itself a working-tree root. An optional local stdio notice SHALL be scoped to the selected repo and its explicitly configured indexed checkout at the pinned revision. HTTP MUST NOT expose topology.

#### Scenario: Main index selected while working in a linked tree
- **WHEN** an operator explicitly selects a local stdio archive, repo, matching indexed checkout and different linked worktree
- **THEN** a read identifies the published revision and provides an actionable local notice without switching indexes or reading live source.

#### Scenario: Independent or unverified checkout
- **WHEN** a caller supplies a nested clone, independent submodule, non-root index location, invalid administrative backlink or unrelated repo
- **THEN** no borrowed-worktree notice is asserted.

#### Scenario: Local archive context changes
- **WHEN** a different indexed checkout or revision is explicitly selected
- **THEN** the preceding checkout attribution cannot be reused without a fresh match.
