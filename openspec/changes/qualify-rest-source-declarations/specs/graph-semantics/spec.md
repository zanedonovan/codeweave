## ADDED Requirements
### Requirement: Non-JavaScript REST fragment evidence
The inspection SDK SHALL distinguish concrete-syntax observations from registered application endpoints and report original source coordinates.
#### Scenario: An isolated method or expression
- **WHEN** an explicitly named supported convention is inspected on a valid literal source fragment
- **THEN** emit only its static route candidates and unresolved handler spelling in original UTF-16 coordinates, never a published call or deployed route.
#### Scenario: Deceptive shape
- **WHEN** a match exists only in comment text or has an unsupported/dynamic path or handler
- **THEN** abstain rather than assigning a concrete route and target.
### Requirement: Source-qualified Spring HTTP method navigation
The project graph SHALL require static evidence at the class, method and imports before connecting a Java route declaration to its local handler.
#### Scenario: A single evidenced controller mapping
- **WHEN** eligible imported Spring annotations decorate a concrete Java controller class and a supported declared method with static paths
- **THEN** publish a declaration-to-method reference with source provenance and registration unverified.
#### Scenario: Ambiguity or retraction
- **WHEN** evidence is removed, conditional, conflicting, compiled-owned or from a lookalike package
- **THEN** a prior heuristic reference MUST NOT survive as an apparent static route.
### Requirement: Gin verb signature shape
A source-local Gin-shaped verb MUST take exactly one positional string before its variadic handler parameter to qualify as an ordinary verb.
#### Scenario: Grouped names are separate inputs
- **WHEN** a method declares two names of type string in one parameter declaration
- **THEN** it cannot receive ordinary verb route/dispatch evidence merely because its grammar has one preceding parameter node.
