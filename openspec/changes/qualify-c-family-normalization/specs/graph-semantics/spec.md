## ADDED Requirements
### Requirement: Inspect individual C-family normalization rules without conflating them with complete extraction
The SDK SHALL apply only the requested supported normalization rule and SHALL keep source coordinates stable. Indexing MUST NOT execute macros, open include targets or publish guessed dispatch edges to approximate an unsupported declaration.
#### Scenario: Explicitly selected annotation and adjacent unrelated token
- **WHEN** a caller asks for a particular annotation rule on a supported declaration beside an unrelated macro, literal, comment, or real identifier
- **THEN** only an eligible span belonging to the selected rule changes and unaffected bytes/newline positions remain intact.
#### Scenario: Parse and compiler evidence are not interchangeable
- **WHEN** a complete pinned test includes unbound macros or an invalid free-function qualifier
- **THEN** raw baseline/candidate assertions, actual compiler controls and unsupported inputs are reported separately without changing original expectations or claiming runtime dispatch.
#### Scenario: An eligible aggregate mask contains supplementary Unicode and CRLF
- **WHEN** full extraction prepares a recognized C linkage guard or Metal attribute containing supplementary Unicode
- **THEN** the aggregate SHALL preserve original line breaks and UTF-16 columns of subsequent source while masking that span, as in the pinned aggregate; its internal buffer need not preserve absolute UTF-8 byte offsets.
- **AND** an individually selected SDK rule MUST leave a non-ASCII replacement span unchanged rather than shifting UTF-8 offsets.
