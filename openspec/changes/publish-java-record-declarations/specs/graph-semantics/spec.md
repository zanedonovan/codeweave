## ADDED Requirements

### Requirement: Explicit Java record scopes in the published source graph

For syntactically valid Java source, the published graph SHALL represent explicit record declarations as class-kind source owners under their exact containing scope. Explicit methods, constants and compact constructors SHALL retain their natural source positions and ownership.

#### Scenario: Explicit top-level and nested record source
- **WHEN** a grammar-proven record declaration contains explicit methods, fields/constants or a compact constructor
- **THEN** publish their exact source ownership and call observations with the record scope; nested record names have their own containing owner, and compiler-implied members are absent.

#### Scenario: Local record and explicit canonical constructor
- **WHEN** a source method contains a grammar-proven local record with an explicitly declared canonical constructor and component accessor
- **THEN** use the existing function-body structural traversal and explicit member extraction, preserving declaration positions and explicit signature; ordinary surrounding members and the pinned compatibility extractor remain unchanged.

#### Scenario: Same-line names and contextual identifiers
- **WHEN** unrelated record declarations have the same simple name and source line, or ordinary Java uses `record` as a method or variable identifier
- **THEN** preserve distinct canonical source-span row identities and their exact owner edges; never infer a record declaration from an ordinary identifier. Local record ownership inside anonymous-class methods follows the existing structural scope traversal.

### Requirement: Record publication preserves explicit authority boundaries

Record publication MUST NOT synthesize implicit record members or signatures, claim runtime dispatch, alter the pinned original compatibility extractor, or weaken independent source/SCIP authority.

#### Scenario: Explicit record graph is independent of Spring event inference
- **WHEN** a record declaration becomes visible in the source graph and is used in an otherwise recognized Spring event publication
- **THEN** preserve the existing record-event refusal and all raw call sites; the record node itself remains indexed, and independently certified non-record Spring event edges are unchanged.
