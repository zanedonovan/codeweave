## ADDED Requirements
### Requirement: Source-qualified named factory call chains
The graph MUST require the observed source call shape and supported declared factory/member arity before deriving a named Go or Rust factory-result member edge. It MUST NOT infer a compatible invocation from an erased normalized reference alone.
#### Scenario: An ordinary call site matches its factory and member declarations
- **WHEN** a unique source-scoped factory has a supported concrete result and both observed argument lists match the supported declarations
- **THEN** the graph preserves navigation to the uniquely selected member with the existing source provenance
#### Scenario: The source site or declaration is unsupported or incompatible
- **WHEN** either argument list does not match the ordinary declaration, proof is absent, source/target authority is ambiguous, or a compiler artifact owns an endpoint
- **THEN** no heuristic factory-member edge is created, stale evidence retracts and a warm publication agrees with a fresh index

### Requirement: Go promoted pointer-method navigation on a factory result
The graph MUST use the unique source-proven embedding route to determine whether an ordinary named Go factory result permits a promoted pointer method. It MUST NOT conflate value and pointer embeddings or create an arbitrary target from competing selectors.
#### Scenario: A value factory result embeds a pointer on its unique method route
- **WHEN** the declared ordinary Go result has a uniquely visible promoted method and pointer receiver access is supported by its exact embedded-pointer route
- **THEN** the graph identifies that source member (not an unrelated same-name method), without claiming runtime execution
#### Scenario: A value route has no embedded pointer or multiple candidates compete
- **WHEN** the non-addressable result cannot select the pointer receiver, a nearer member shadows it, or embedding paths compete or cannot be proven
- **THEN** the heuristic member relation is withheld or retracted and warm publication agrees with fresh indexing
