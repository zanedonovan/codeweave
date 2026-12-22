## ADDED Requirements
### Requirement: Declared C# type dependencies
Local indexing MUST expose the source type declarations used in supported nominal signature slots, without treating them as runtime imports, injection, constructors or calls.
#### Scenario: Explicit return and argument types
- **WHEN** a scoped public class, interface, struct or record uniquely matches a source type indicated in a validated field, property, method result, parameter or generic-argument position
- **THEN** the declaration that owns that occurrence has a references edge to that type at the real signature site.
#### Scenario: Primary constructor
- **WHEN** a class has declared primary-constructor parameter types, even when an unrelated parameter attribute lacks a declaration
- **THEN** the class references the matched declared types, not the attribute, its arguments or a presumed runtime implementation.
#### Scenario: Ambiguous binding or changes
- **WHEN** confusable namespaces, generic arity, lexical shadows, duplicate types, project or compiler coverage prevent confirmation
- **THEN** the heuristic does not invent an edge; source or scope changes retract stale edges consistently with independent fresh indexing.
