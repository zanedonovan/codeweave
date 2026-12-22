## ADDED Requirements
### Requirement: Bounded embedded checkout selection
The scanner MUST distinguish an opted-in embedded checkout from unrelated ignored files and skipped linked worktrees and MUST bound ignored directory discovery.
#### Scenario: Parent ignores two sibling checkouts
- **WHEN** only the first child is opted in
- **THEN** only that child is selected, the sibling can be explicitly listed as skipped, and the child checkout's own ignore rules apply.
#### Scenario: Scope under an ignored directory
- **WHEN** queried before a file exists
- **THEN** directory ancestors of selected roots SHALL be traversable without admitting their ignored loose siblings, dependency directories, or symlink targets.
