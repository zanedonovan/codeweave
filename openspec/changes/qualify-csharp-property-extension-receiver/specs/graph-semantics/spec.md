## ADDED Requirements

### Requirement: Bounded declared C# property extension receiver evidence
On Linux the indexer SHALL derive source declaration navigation for a direct typed parameter property's exact imported extension method only from complete admitted held project-marker source evidence and the exact native raw call and declaration anchors. The result SHALL be labeled heuristic with no runtime or classpath verification.

#### Scenario: Explicit unambiguous extension declaration
- **WHEN** a caller uses a direct public property's declared receiver, an explicit namespace import and exactly one eligible public static extension declaration under the same complete source scope
- **THEN** link the exact method declaration at the existing raw call coordinate without altering raw extraction or ordinary receiver evidence.

#### Scenario: Competition or insufficient authority
- **WHEN** a declared receiver member or an implicit System.Object member name may take precedence, the extension/namespace is competing, unsupported, omitted or compiler-covered, or the held source scope is incomplete or changes
- **THEN** withhold the new extension relation or refuse the changed publication rather than guessing or opening omitted bodies.

#### Scenario: Incremental publication and scope
- **WHEN** source or metadata-only admission changes retract the certificate
- **THEN** update the derived revision/evidence consistently with a fresh index and preserve ordinary no-op behavior when the certificate is unchanged.
