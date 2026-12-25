## ADDED Requirements

### Requirement: Qualify a directly allocated local Go gRPC implementation

The indexer SHALL recognize a direct unary service registration that uses one immediately preceding local binding to an explicitly imported empty concrete named struct pointer, provided its declaration and exact argument use are unambiguous and every existing registrar, module, descriptor, method signature and compiler authority guard succeeds. It MUST NOT infer a registration from names, arbitrary aliases, a helper, or an interface-typed binding.

#### Scenario: Explicit single local binding

- **WHEN** a fresh vendor registrar is followed by a single short, inferred var, or exactly matching concrete pointer-typed var allocation, a direct generated unary expression-statement registration using that binding, and the registrar return
- **THEN** the graph SHALL expose the same registered implementation relationship as the inline allocation, anchored at the actual registration site without inventing calls.

#### Scenario: Insufficient local or service authority

- **WHEN** the binding is reassigned, group-declared, ambiguous, interface-typed, initialized by an unknown expression, used through another name, or the registration is conditional, deferred, concurrent, duplicated or otherwise unqualified
- **THEN** the new proof SHALL abstain; existing module, descriptor, SCIP and signature guards remain mandatory.

#### Scenario: Revise derived navigation

- **WHEN** a previously qualified binding is edited or removed
- **THEN** reindexing MUST retract stale derived relations, agree with a fresh index, and preserve the extraction cache as source-only facts.
