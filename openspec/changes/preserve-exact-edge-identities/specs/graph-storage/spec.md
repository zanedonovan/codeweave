## ADDED Requirements

### Requirement: Preserve exact edge identity in atomic graph publication
The store MUST persist an exact typed edge only once per contributing file and repo snapshot. It SHALL preserve different endpoints, kind, null/zero and different source positions, provenance and metadata.

#### Scenario: An extraction emits many identical call sites
- **WHEN** a publisher passes duplicate typed edges and another real target
- **THEN** the durable graph file and edge counts agree on the exact unique entries and the repeated site does not mask the other target in a bounded traversal.

#### Scenario: Same source coordinates carry different evidence
- **WHEN** only the provenance or metadata differs
- **THEN** both independent evidence records survive publication and repeat publication is idempotent.
