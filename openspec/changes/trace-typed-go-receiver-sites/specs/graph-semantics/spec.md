## ADDED Requirements
### Requirement: Scope-bound Go receiver navigation
The native graph MUST use the declared concrete receiver identity to resolve a supported direct method call or one-hop named-field call. It MUST NOT infer a link from an unqualified member name alone.
#### Scenario: Explicitly typed local declaration
- **WHEN** a supported formal parameter, method receiver or freshly initialized local has a uniquely evidenced local concrete type and a compatible method
- **THEN** the call site links to that method declaration with source evidence.
#### Scenario: Named field and external namesake
- **WHEN** a source method calls the method of a named field whose static type is confirmed
- **THEN** a supported concrete local field links to its unique method, but an imported or interface field does not silently bind to a same-named local type.
#### Scenario: Changed or unverified declaration
- **WHEN** a binding, target, or owner becomes ambiguous, reconfigured, compiler-owned or absent
- **THEN** a warm run retracts unsupported heuristic sites without changing compiler-owned facts, matching a fresh run.
### Requirement: Exact receiver-corpus observations
Paired validation MUST preserve each unchanged original runtime title, source declaration, parameter provenance and assertion outcome without converting incompatible inputs into successes.
#### Scenario: Compiler-invalid private member
- **WHEN** an original expects navigation to a C# method inaccessible from the caller
- **THEN** its literal result and separately compiler-checked corrected control are reported independently.
