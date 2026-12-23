## ADDED Requirements
### Requirement: Validated artifact operands cannot silently discard compiler coverage
Each requested operand MUST independently contain an admissible nonempty regular artifact. Publication MUST decode every selected nonempty artifact, reject contradictory documents, and retain the prior snapshot on error.
#### Scenario: An unfinished peer is present
- **WHEN** a selected directory contains a complete compiler artifact and a zero-byte ordinary sibling
- **THEN** the complete artifact contributes its documents; an explicitly requested empty leaf or an independent empty-only directory remains an error
#### Scenario: Conflicting or incomplete compiler evidence arrives
- **WHEN** a nonempty payload is malformed, conflicts with another document, or a previous document disappears without acknowledgement
- **THEN** the prior snapshot remains visible and the invalid run cannot claim a fresh publication
### Requirement: Diagnostic grouping is not a compiler identity
Symbol inspection MUST keep the full versioned identity distinct from any optional package or version-neutral diagnostic labels.
#### Scenario: Two compiler-declared versions contain the same member
- **WHEN** a consumer points to one exact package version
- **THEN** only the unique matching compiler definition can be the target; a namesake version must not be substituted
