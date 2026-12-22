## ADDED Requirements
### Requirement: Certify bounded member-call grammar gaps without guessing semantics
The indexer SHALL preserve original bytes and source positions and MUST distinguish syntax recovery from a proven call target or observed runtime execution.
#### Scenario: Explicit C++ symbolic member invocation
- **WHEN** a file has only the documented grammar defect on a direct identifier receiver with explicit operator+ or operator[] and a complete byte-aligned reparse certifies each original access and argument list
- **THEN** the indexer SHALL retain the written operator reference and original coordinates, with a source-free partial-parse diagnostic, never a placeholder symbol.
#### Scenario: Kotlin empty terminal member
- **WHEN** a single-line class with only a terminal function with an empty block has the known missing hidden semicolon and a spare ASCII whitespace byte, and a complete control preserves all visible syntax and ranges
- **THEN** extraction and syntax consumers SHALL accept the same certified file and disclose its partial status.
#### Scenario: Other errors, ambiguous target or missing target
- **WHEN** a control fails, a scope or overload is ambiguous, or the declared factory result lacks the requested method
- **THEN** the indexer MUST refuse an unrelated malformed input and MUST NOT connect a typed call to a same-named decoy.
