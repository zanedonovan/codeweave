# Graph storage

## Purpose
Keep code navigation available to a team without a Google account or an external database, while ensuring every result belongs to an identifiable snapshot.

## Requirements

### Requirement: Provider-independent atomic publication
An index or sync SHALL publish a repository-scoped SQLite revision atomically; an individual query SHALL read one consistent snapshot, including the revisions of other repositories it cites.

#### Scenario: Reader during a concurrent publish
- **WHEN** a writer replaces a repository during a graph query
- **THEN** the returned node identities, edges and revisions belong to one read snapshot, not a combination of the old and new graph.

#### Scenario: Delete and resync
- **WHEN** an indexed file is removed and a successful sync publishes the next revision
- **THEN** queries of the new snapshot do not use the removed file's stale nodes or stored text.

### Requirement: Explicit retention
The indexer MUST NOT store complete source bodies by default. A caller MAY opt in to retention; explicitly resyncing without it SHALL remove previously retained source from the current revision.

#### Scenario: Local source is not implicitly shared
- **WHEN** a client asks a remote graph for a body indexed without retention
- **THEN** the result indicates the source is unavailable rather than opening a checkout.
