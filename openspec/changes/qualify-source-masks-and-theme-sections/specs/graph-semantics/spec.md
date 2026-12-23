## ADDED Requirements
### Requirement: Bounded source masking and local theme navigation
A source scanner SHALL distinguish a UTF-16-length lexical projection from byte-indexable original source and from execution. The indexer MUST NOT choose an unrelated theme section by matching a basename.
#### Scenario: Comments and Unicode
- **WHEN** a caller masks known-language source with comments, literal examples, supplementary characters and CRLF
- **THEN** the mask preserves original line feeds and UTF-16 positions and does not create graph edges from strings or comment contents
#### Scenario: Local template section
- **WHEN** an admitted theme template names an unambiguous section with a direct literal, and the same theme has an exact section file
- **THEN** a navigation edge points to that file with its original source position, not to an identical name in a different theme
#### Scenario: Ambiguous or absent source
- **WHEN** a section type is duplicated, missing, computed, path-like, or the specific file is absent
- **THEN** the graph abstains and removes stale derivations on a successful rescan
