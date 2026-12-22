## ADDED Requirements
### Requirement: Distinguish import facts and dependency reachability from callable bindings
The index MUST NOT promote an unresolved import spelling or structural interface match to a verified runtime call. Offline verification SHALL exercise public extraction and published dependency queries separately.
#### Scenario: An import or re-export establishes a file dependency
- **WHEN** source declares an import or re-export with one identifiable in-scope provider
- **THEN** the module dependency can be reported without inventing calls when the imported value is never invoked; unresolved roots and competing source definitions remain explicit.
#### Scenario: A Go interface or Python source root is unbound
- **WHEN** only structural compatibility or a matching basename is available
- **THEN** unchanged assertion outcomes and source-corrected positive/negative controls MUST remain separate, without reporting guessed dispatch or assuming the interpreter search path.
### Requirement: Admit a narrowly spelled free inline function without accepting invalid cv-qualified free functions
The isolated normalization and parser SHALL retain subsequent source coordinates and protect unrelated identifiers, qualified invalid free functions, comments, raw literals and directives.
#### Scenario: Known inline spelling before a plain completed free definition
- **WHEN** a listed underscore-prefixed inline spelling is followed at translation-unit scope by a simple declared return type, name, balanced parameters and immediate body
- **THEN** the declaration can be indexed by its actual name without inferring a macro value or changing the coordinates of the name.
#### Scenario: The token is not that definition
- **WHEN** the tokens are in a directive, expression or string, the function is cv-qualified at translation-unit scope, or the declaration shape is ambiguous
- **THEN** the free-function exception MUST abstain and leave those bytes alone.
