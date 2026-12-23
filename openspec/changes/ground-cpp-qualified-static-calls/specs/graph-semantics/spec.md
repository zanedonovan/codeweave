## ADDED Requirements
### Requirement: Resolve source-supported qualified C++ static calls
The native graph SHALL admit a heuristic call only when the caller and out-of-line definition see the same direct project header, declaring that qualified public static method and a compatible aggregate parameter.
#### Scenario: Explicit call with a checked source definition
- **WHEN** a caller uses namespace, class and member explicitly and its literal aggregate matches a unique compatible declaration and body
- **THEN** the graph records the source caller, target definition and call coordinate without requiring a compiler at runtime.
#### Scenario: Ambiguity or invisible declaration
- **WHEN** the declaration or body is missing, overloaded, blocked, duplicated, compiler-owned or not reachable through the same header
- **THEN** the native heuristic abstains and a sync that removes the proof also removes a previously accepted call.
