## ADDED Requirements

### Requirement: Independent local graph-query semantic comparison
Local navigation and search acceptance SHALL distinguish actual stored edge multiplicity/kind/provenance, exact node/endpoint identity, normalized visible admitted navigation and current-publication qualification, ranked or wildcard search, literal bounded catalog and runtime behavior. The same source bytes SHALL be independently indexed through the actual upstream local SQLite driver and actual candidate local production path.

#### Scenario: The local source oracle is independently indexed
- **WHEN** the same source is indexed through the actual upstream local SQLite driver and actual candidate local production path
- **THEN** no name-only or captured-reference graph substitution SHALL be used to manufacture agreement.

#### Scenario: Exact local source identities differ
- **WHEN** the two local indexers report differing native IDs, source coordinates, declaration representation, provenance, missing or ambiguous endpoints
- **THEN** the comparator SHALL map only unique source-backed exact identities, retain all one-sided/ambiguous rows and raw display fields, compare full observed result sets or multisets and counts, and SHALL NOT count intersection-only equality or guessed owner matching as parity.

#### Scenario: Navigation and ranked search
- **WHEN** callers, callees, impact, BFS or exact token/prefix/substring/typo and field-filter queries run on independently indexed source
- **THEN** the verifier SHALL use actual production navigation/search operations and preserve direction, depth, root, containment, selected actual identity, top-hit/source-site and bounded result semantics; original first-neighbor representation and native multi-site evidence SHALL be distinguished when different. A qualifier SHALL NOT be interpreted as executed runtime, numerical relevance scores SHALL NOT be treated as calibrated comparable probabilities, and ranked NOCASE/co-location or LIKE wildcard search SHALL NOT stand in for the exact literal case-sensitive store catalog. Actual observed original finite limits and case/wildcard/prefix-bound differences remain explicit.
