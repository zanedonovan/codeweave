## ADDED Requirements
### Requirement: Qualified generated hook caller edges
A heuristic cross-file generated-hook call MUST be backed by the actual producer and consumer source declarations.
#### Scenario: Explicit generated React hook export and import
- **WHEN** an exact React RTK Query createApi and its literal endpoint generate a uniquely identified direct destructured exported hook, and an admitted relative named value import is called at an unshadowed source site
- **THEN** the graph preserves the call to that hook declaration, distinct from the generated hook-to-endpoint relation
#### Scenario: Incomplete or conflicting hook identity
- **WHEN** the producer, import, lexical binding, competing source, export, or compiler ownership is unsupported or ambiguous
- **THEN** no new heuristic consumer edge is invented

### Requirement: Source-qualified local Java field invocation
An explicit Java field receiver MUST have bounded same-unit evidence before supporting a declaration-level method edge.
#### Scenario: Direct same-default-package-unit field invocation
- **WHEN** plain top-level classes in one compilation unit establish an ordinary instance field type and a direct explicit this.field.noArgs() invocation of one uniquely identified accessible ordinary nonstatic method
- **THEN** the graph preserves a possible-virtual edge to that declared method with the actual call site and no runtime verification claim
#### Scenario: Incomplete or conflicting Java receiver identity
- **WHEN** a caller, type, field, method, visibility or ownership is uncertain, inherited, nested, generic or compiler-owned
- **THEN** no new heuristic receiver edge is invented
#### Scenario: Source edit and republish
- **WHEN** the admitted source witnesses are edited or withdrawn
- **THEN** warm and fresh publication agree, and unchanged input does not cause a second publication
