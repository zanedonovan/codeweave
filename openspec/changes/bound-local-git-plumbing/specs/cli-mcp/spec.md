## ADDED Requirements
### Requirement: Bounded local Git subprocess waits
On supported Unix targets (macOS and Linux), local Git metadata observations and immutable commit materialization SHALL bound their owned child pipe I/O and exit waits by a monotonic operation deadline while preserving existing input and output limits.
#### Scenario: Stalled metadata subprocess
- **WHEN** an owned Git metadata subprocess does not complete within the deadline
- **THEN** the observation is unavailable without representing a clean worktree or exposing command output; when before/after indexing observations differ, the existing changed-during-index status remains possible.
#### Scenario: Stalled or malformed batch reader
- **WHEN** an owned Git batch reader stalls or sends an oversized, short or invalid response
- **THEN** the operation fails closed, closes its pipes and attempts bounded cleanup of only the owned child or proven group.
