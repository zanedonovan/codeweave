## ADDED Requirements

### Requirement: Exact local stored SCIP inventory
The local catalog SDK SHALL return selected stored SCIP node pins and reference groups at one explicit published repository revision. It MUST NOT read retained or checkout source, invoke a compiler or infer a graph target.

#### Scenario: Source-free archive
- **WHEN** a caller requests exact canonical indexed paths from a published source-free archive
- **THEN** the SDK returns the revision, selected pins, and reference groups derived solely from stored records; the graph, retention state and revision remain unchanged

#### Scenario: Exact owner and grouping
- **WHEN** reference rows have stored SCIP keys and owning node identities
- **THEN** group by the owner node's indexed file, raw full key and stored kind; count every stored record and return the minimum non-null stored line or null, never a reconstructed source occurrence

### Requirement: Complete local pin counts are not resolution
A reference group SHALL report the count of stored nodes with its exact full key across the same repository, regardless of selected file. Zero, one and many MUST NOT imply external ownership, a unique compiler target, or inferred edges.

#### Scenario: Version and peer decoys
- **WHEN** an exact key has multiple local nodes, similarly named version-distinct keys and an identical key in a peer repository
- **THEN** only byte-identical same-repository stored node keys contribute to the count and selected pins remain distinct exact rows

#### Scenario: Old pinned view
- **WHEN** another reader observes a later sync that deletes or replaces a pin
- **THEN** the old view retains its prior counts and revision, while a new view agrees with an independently fresh archive for the current inputs

### Requirement: Bound inventory before filtering or grouping
The SDK MUST validate the existing exact path input and ownership/identity, count all selected node and reference rows before key filtering, and bound the whole same-repository node census. Exceeding any record, key, aggregate, decode, or serialized reply cap MUST fail without a partial inventory.

#### Scenario: Empty or excessive evidence
- **WHEN** null-key records, repeated groups, nonselected nodes or long stored keys would exceed the specified bounds
- **THEN** the SDK refuses instead of returning a partial count or an invented zero; missing or empty valid selections do not assert coverage

#### Scenario: Invalid stored identity
- **WHEN** selected ownership, stored scalar or line identity is invalid, or the complete local key census cannot be trusted
- **THEN** the request fails closed without opening source, changing the archive or consulting another repository
