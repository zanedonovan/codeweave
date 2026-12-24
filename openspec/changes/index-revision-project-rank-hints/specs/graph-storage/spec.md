## ADDED Requirements

### Requirement: Revision-bound private rank hints
The store SHALL atomically publish validated bounded project-name hints in the exact repository revision as the graph. The revision identity SHALL bind admitted input digests and hint disposition. Unproven manual or legacy writes SHALL NOT certify hints.

#### Scenario: Snapshot publication and revocation
- **WHEN** full indexing publishes a repository revision or a manifest becomes absent or invalid
- **THEN** its bound hints are updated or revoked in the same transaction, with pinned old and fresh-equivalent current reads

#### Scenario: Legacy or stale marker
- **WHEN** the archive has no certified hint row or its revision marker fails to match the held repository revision
- **THEN** ranking uses only the existing safe repository-ID fallback
