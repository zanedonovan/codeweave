## ADDED Requirements

### Requirement: Distinct bounded selected-only repository certificate and atomic transition
A selected-file-local publication SHALL bind the exact current selected catalog, per-language/source hash identity, certifier/derivation version, selected checkout binding and distinct selected revision domain with source-free native graph facts in one repository-scoped SQLite transaction. It MUST NOT synthesize ordinary scoped units, retained source, compiler authority, full-scan accounting or rank hints.

#### Scenario: Pinned reader during first or warm selected publish
- **WHEN** an authorized first selected-only operation or manual current-profile same-exact-set refresh succeeds while another reader pins the existing repo/peer snapshot
- **THEN** the new reader sees exact current selected catalog/facts and only selected evidence; the pinned reader and peer facts remain unchanged
- **AND** an identical validated selected refresh reports unpublished no-op, not an actual full publication, and changed source bytes in the same exact accepted selected set produce a new selected revision without false ordinary/full proof.

#### Scenario: Invalid marker, competing writer or later failure
- **WHEN** the initial marker has a malformed/foreign-owned fact, invalid or null-token ranking marker, missing/forged proof, the expected repo revision or external commit guard changes, an identity sample changes, or SQLite fails during replacement
- **THEN** the whole graph/evidence mutation rolls back or refuses before touch; no other repo or unrelated archive row is deleted or rebound, and no successful publication is reported.

#### Scenario: Archive replaced before initialization or stale sidecar
- **WHEN** a caller-created or previously reader-bound main inode/parent is replaced before the SQLite writer has been verified, or a stale regular sidecar exists at the intended fresh archive name
- **THEN** initialization or mutation refuses before affecting that replacement, old inode or stale sidecar data, with no silent sidecar deletion or schema initialization in an unauthorized file.

#### Scenario: Full reconciliation and repair authority
- **WHEN** a selected-only repository is explicitly fully indexed or a repair-derived operation is attempted
- **THEN** only actual successful full scanning can replace selected-only evidence with a distinct real full revision and scan receipt (including actual rank evidence if eligible), matching independently fresh full logical graph/revision
- **AND** repair-derived refuses the selected-only scope, and readers never reinterpret missing full evidence as known complete or current checkout state.

### Requirement: Validate existing schema and clean repository markers
A valid initialized marker MUST contain no published facts or evidence, including any optional canonical project-rank row. Before semantic reads and mutation, existing archive schema and exact ownership MUST be validated. For a fresh main archive, exact `-wal`, `-shm` and `-journal` names MUST also be absent (even regular stale sidecars refuse).

#### Scenario: Invalid marker or stale sidecar
- **WHEN** any existing schema, ownership, marker or sidecar proof fails
- **THEN** refuse before semantic reads or mutation, without deleting evidence.

### Requirement: Bind actual SQLite open before initialization
Carry the retained exclusively-created or reader-bound main-file and parent identity into the verified SQLite NOFOLLOW/VFS identity open; validate it against the SQLite handle and visible binding before writable initialization/schema/migration/healing, not merely after a replacement was already initialized. The writer MUST refuse if this identity cannot be verified.

#### Scenario: Archive binding changes before SQLite initialization
- **WHEN** the created or reader-bound identity is replaced or cannot be verified against the actual SQLite handle and current visible binding
- **THEN** refuse before writable initialization or mutation of the replacement.

### Requirement: Atomic scoped mutation with bounded identity fence
Within IMMEDIATE the writer SHALL recheck expected marker/revision, same-connection external-commit guard, and held checkout/leaf/ancestor/archive/lease bindings including proved actual canonical spelling and distinct inode ownership. No peer-owned FK-dependent or ambiguous FTS rows may be erased as collateral damage.

#### Scenario: Failure or unexpected ownership
- **WHEN** a source, scope, revision, archive, lease, transaction or ownership proof changes or fails
- **THEN** refuse or roll back the scoped graph/evidence mutation, preserving peer and pinned reader state.

### Requirement: Legacy and incompatible selected certificates fail closed
Older read-only archives/clients retain safe unqualified state without a schema bump; an invalid, stale, legacy, forged or scope-incompatible certificate MUST NOT be silently reused or upgraded.

#### Scenario: Incompatible proof
- **WHEN** a reader observes old unqualified evidence or the selected writer encounters invalid or incompatible evidence
- **THEN** readers retain safe unqualified state and the writer refuses rather than silently upgrading it.
