## ADDED Requirements

### Requirement: Explicit reconstruction of attributable derived rows at the same source revision
The local writer SHALL support explicitly authorized reconstruction of one current metadata-only ordinary native worktree publication from its unchanged authorized source manifest. Repair SHALL NOT be implicit schema migration, source update, archive salvage, global cleanup, or a new source-retention policy.

#### Scenario: An eligible published source revision has damaged derived rows
- **WHEN** the owner has selected the exact current existing archive, named repository and revision, with current ordinary profile/provenance and an unchanged bounded source manifest
- **THEN** the writer SHALL verify the canonical schema before any semantic archive read, re-extract from all held current source inputs using the existing full-publication-certified ordinary derivation without trusting old raw graph/cache facts or the ordinary no-change shortcut, recompute the identical revision and equality of freshly derived current units/health to the prior bounded full certificate, and atomically replace only attributable repository rows including target orphan references/edges. It SHALL preserve real distinct edge sites and published source-retention policy, and SHALL NOT delete unknown/unattributable FTS rows or alter other repositories.

#### Scenario: Authority, shape or content is not proven
- **WHEN** source/manifest/revision/proof/schema, owner-held archive/checkout, lease or retention/SCIP or target rank-hint/manifest constraints are missing, ambiguous, stale, oversized, malformed or changed
- **THEN** the repair SHALL refuse before graph mutation, shall not migrate or create an archive, shall not fall back to ordinary sync or a wider reader, and SHALL NOT expose untrusted values or source in the refusal.

#### Scenario: Ownership of a potentially cascaded row is uncertain
- **WHEN** the bounded complete certified foreign-key dependent census detects a non-target-owned dependent, target row with a foreign parent, a damaged ambiguous association, an unassignable derived row or cannot prove all target deletion cascades are scoped
- **THEN** the writer SHALL refuse before any DELETE, and SHALL repeat every canonical schema and ownership/cascade check inside the same immediate write transaction. Legitimate same IDs with proven distinct own-repo parents are not cross-scope authority. No peer graph, FTS or provenance row may be removed indirectly.

#### Scenario: Another writer commits the same source revision before repair
- **WHEN** a different SQLite connection commits after repair admission (including a same-revision ABA), or exact revision/identity/manifest verification no longer agrees when the immediate write transaction starts
- **THEN** the writer SHALL reject using the same-connection external commit fence and exact scope check rather than overwrite a newer publication, even if its content-derived revision string is unchanged.

#### Scenario: Replacement cannot commit
- **WHEN** an actual SQLite failure, cancellation, mismatch or observed authority loss occurs before the repair commits
- **THEN** the complete scoped transaction SHALL roll back; pinned old readers and fresh readers retain the prior logical graph, including pre-existing damage. After success, pinned old readers retain their earlier SQLite view and fresh readers see rebuilt rows at the same logical source revision. A later postcommit observation failure SHALL NOT be described as rollback.
