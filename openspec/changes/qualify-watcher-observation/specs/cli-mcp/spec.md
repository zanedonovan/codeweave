## ADDED Requirements

### Requirement: Bounded watcher observation
A successful daemon MCP result for the explicitly watched repository SHALL include bounded, counts-only post-read observer metadata under codeweave/watch. This SHALL NOT imply checkout freshness, alter indexed source or its byte budget, or expand the existing tool grant.

#### Scenario: Pending native change
- **WHEN** a filesystem event is pending during a successful indexed read
- **THEN** the response retains its indexed revision and the observation distinguishes pending named paths or full reconciliation without revealing names.

#### Scenario: Failed publication and recovery
- **WHEN** the watcher has a retry or degraded state
- **THEN** the observation reports that state and the previous indexed snapshot remains available until a real successful publication.

#### Scenario: Unwatched repository or failed tool
- **WHEN** the call uses a standalone transport, a different repository, a listing or a failed tool
- **THEN** no watched-repository observation is attached, and the original access rules apply.

### Requirement: Uncertified historical archive
A genuinely historical archive with qualifier rows but no current publication certificate SHALL NOT assert qualified heuristic call evidence merely from those rows.

#### Scenario: One sibling republished
- **WHEN** the P12 producer's original archive is opened read-only, then only one repository is republished
- **THEN** the untouched sibling remains unqualified and only the republished repository can gain qualification.
