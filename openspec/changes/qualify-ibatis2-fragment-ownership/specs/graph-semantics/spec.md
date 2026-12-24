## ADDED Requirements
### Requirement: Certify local XML SQL-fragment authority
Published heuristic SQL-fragment edges SHALL require a bounded, fully consumed XML source authority and actual unique source ownership. Raw syntax facts SHALL remain distinct from that authority.

#### Scenario: Literal legacy source in both namespace modes
- **WHEN** an unprefixed well-formed legacy sqlMap contains an ordinary literal statement include of a unique earlier local sql fragment and the disabled and enabled statement-namespace key modes agree on that concrete source declaration
- **THEN** the source graph SHALL expose a source-positioned reference to that fragment, not a Java interface link, a modern mapper link or proof of SQL execution.

#### Scenario: Competing, unverified or opaque authority
- **WHEN** duplicate or dynamic identities, a namespace-mode disagreement, unbound cross-map/nested contexts, compiler ownership, unmatched source positions, malformed XML/attribute syntax or opaque unsupported markup prevents source proof
- **THEN** the heuristic graph SHALL abstain; it SHALL NOT expand entities, fetch a DTD or select a deployed SQL configuration.

#### Scenario: Edits and compatibility
- **WHEN** a previously admitted fragment or its authority is changed, removed, made ambiguous and restored
- **THEN** publication SHALL retract or restore references like a fresh index and no-op on unchanged input; existing modern vendor-specific source constraints and raw syntax identities SHALL remain intact.
