## ADDED Requirements
### Requirement: Preserve callback identities and same-scope constant reads
The graph SHALL distinguish evidence-backed callback references, constant reads and actual calls, without synthesizing ambiguous or self targets.
#### Scenario: Positive and negative callable references
- **WHEN** a caller uses a named callable as a value and exactly one allowed lexical, explicit-import or type-owner anchor proves its target
- **THEN** the graph MUST record a references edge with original source location and callback provenance; a shadowed name, bare unrelated member or invalid receiver MUST NOT acquire an edge from name similarity.
#### Scenario: Local data and cache policy
- **WHEN** an enabled compatible value-read scope observes a file/class constant, or when the value-read option is disabled
- **THEN** evidenced reads MUST identify their actual target and remain distinct from callback/call edges, while disabled or shadowed reads MUST NOT reappear from derived or raw cache reuse.
#### Scenario: Real lifecycle observation
- **WHEN** an original assertion asks about leftover unresolved records or reindex stability
- **THEN** only actual persisted or source-keyed derived records MUST be used, a missing test API MUST NOT silently satisfy the assertion, and stale resolutions MUST NOT hide intact raw rebinding evidence.
