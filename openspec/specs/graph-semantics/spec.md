# Graph semantics

## Purpose
Distinguish source-grounded navigation from speculation so agents can inspect code relationships without confusing possibilities with runtime events.

## Requirements

### Requirement: Identifiable relationships
A graph edge SHALL retain its kind, identifiable source and destination, and provenance. The reader MUST NOT interpret imports, references, overrides or mutually exclusive platform implementations as proof of direct function calls.

#### Scenario: Static evidence versus execution
- **WHEN** the graph can identify a reference but no actual direct call
- **THEN** navigation distinguishes the relationship kind or abstains; it does not assert observed invocation.

### Requirement: Ambiguity and useful evidence
A resolver SHALL confine inferred bindings to applicable project, import and declaration scope. An unresolved or ambiguous target MUST NOT be promoted to a unique destination merely because it shares a short name.

#### Scenario: Two classes with the same short name
- **WHEN** two packages declare a class with the same name and the caller explicitly imports one
- **THEN** unrelated same-named declarations do not stand in for the imported symbol.

### Requirement: Bounded exploration
Explore SHALL return bounded snapshot evidence and disclose truncation. It MUST NOT advertise a token saving merely because a response has fewer bytes.

#### Scenario: Large symbol bodies
- **WHEN** returned content exceeds the response budget
- **THEN** the output remains bounded and its surviving edges identify endpoints included in the response.
