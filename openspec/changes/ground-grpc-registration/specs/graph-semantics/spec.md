## ADDED Requirements

### Requirement: Navigate a statically registered Go gRPC implementation without inventing calls

The indexer SHALL distinguish an explicit, source-qualified Go gRPC service registration from a method-name match. Where generated registrar and descriptor evidence, call-site service type and registered server method signature uniquely agree, it SHALL expose a typed implementation relationship and MUST NOT label the generated fallback body as calling the application method.

#### Scenario: Explicit compatible application registration

- **WHEN** a Go module imports its generated service package, registers a concrete application server against the genuine grpc registrar, and the unary RPC and implementation use the same canonical request, response and context types
- **THEN** the graph SHALL expose a source-anchored noncall relationship to the registered server's implementation and retain the registration site.
- **AND** ordinary direct-call traversal MUST NOT report that the generated unimplemented fallback calls the application method.

#### Scenario: Malformed reference fixture is not registration

- **WHEN** the pinned `frameworks-integration.test.ts` fixture puts generated-looking fallback methods and same-spelled keeper methods in different Go packages in one directory, without a service interface, import evidence or registration
- **THEN** the two name-only candidate links MUST NOT be emitted as application calls or as registered implementations.

#### Scenario: Reject ambiguous or stale service evidence

- **WHEN** the concrete registration is removed, an unrelated package/registrar/type is used, a method is incompatible or ambiguous, or the relevant document is compiler-owned
- **THEN** the indexer MUST NOT substitute a globally same-named implementation; reindexing MUST retract a previously inferred binding whose proof disappeared.
