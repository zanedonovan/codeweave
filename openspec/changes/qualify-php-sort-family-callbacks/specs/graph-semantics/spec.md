## ADDED Requirements

### Requirement: Anchored PHP sort-family callback values

The PHP source-only callback bridge SHALL support explicit lower-case usort, uasort and uksort only under the existing exact builtin argument, signature, source load, raw reference, unique provider and publication authority. Each builtin SHALL retain distinct provenance, and the relation MUST be a possible source-supported function reference, not a call edge or runtime verification.

#### Scenario: Explicitly loaded comparator

- **WHEN** a caller uses the existing admissible array parameter and literal second callable argument of an eligible sort builtin, and the exact require_once provider contains one admissible comparator
- **THEN** the graph SHALL publish a heuristic reference at the original raw literal coordinate, preserving raw identity and refusing unrelated providers.

#### Scenario: Ambiguous or unqualified authority

- **WHEN** the builtin is shadowed, argument slot or literal shape does not match, provider signature/load/path/definition is not unique, value references are disabled or compiler source is covered
- **THEN** the affected inferred reference SHALL be absent and unaffected qualified siblings remain; warm and fresh results agree and restoration recovers exact revision.
