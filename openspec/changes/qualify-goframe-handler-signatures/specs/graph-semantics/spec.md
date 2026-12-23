## ADDED Requirements
### Requirement: Qualify reflected GoFrame handler candidates
A local GoFrame route declaration SHALL identify a possible handler by direct compatible source signatures and a unique same-scope request identity, without claiming dispatch registration or runtime invocation.
#### Scenario: An ordinary exported compatible controller
- **WHEN** a unique direct request struct bears a recognized literal Meta route, and a unique exported method accepts context.Context and a pointer to that request with a Req-suffixed name and two results, a directly declared Res-suffixed result and a proven predeclared error
- **THEN** the graph SHALL retain the route declaration and MAY link the method as a source-level potential handler, without restricting the first result to a struct pointer.
#### Scenario: Invalid, ambiguous or compiler-owned candidate
- **WHEN** the method is unexported, reserved for lifecycle, signature-incompatible, potentially shadowed, outside the proven scope, or the required endpoint has multiple declarations or compiler authority
- **THEN** heuristic navigation SHALL NOT fabricate a unique handler; compiler coverage SHALL NOT remove ambiguity from the candidate census.
#### Scenario: Tagged Meta after other direct fields and source changes
- **WHEN** a unique directly declared authentic Meta field bearing a supported literal path occurs after other fields, or a request or result signature changes
- **THEN** the graph SHALL anchor the declaration to the actual request and represent the tag's source coordinates; warm recomputation SHALL agree with fresh indexing and retract invalidated inferred targets, with no change to unrelated stable IDs.
### Requirement: Abstain from an uninitialized canonical Gin engine
The route candidate derivation SHALL distinguish a call to a recognized imported constructor and an external composite Engine literal.
#### Scenario: Bare external Gin Engine literal
- **WHEN** a parsed application constructs an external Gin Engine as a composite literal without the supported constructor evidence
- **THEN** the graph SHALL NOT infer a registration through that receiver; a separate source-local typed engine shape need not be rejected by this external-library guard.
