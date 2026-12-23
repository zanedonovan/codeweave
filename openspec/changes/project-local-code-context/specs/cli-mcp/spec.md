## ADDED Requirements
### Requirement: Snapshot-bound local task context
The local CLI SHALL provide structured task context and an explicit Markdown view of the same bounded evidence, without adding an MCP grant. It SHALL not read the live checkout or return withheld or unretained content.
#### Scenario: Cite concrete indexed evidence
- **WHEN** a caller requests context for a named symbol
- **THEN** the report distinguishes search entry points and traversed nodes, includes only closed graph edges, pins revisions, bounds the result and identifies the source of each returned code block.
#### Scenario: Retention or options exclude content
- **WHEN** content was not retained, is protected, or source inclusion is disabled
- **THEN** the report never obtains it from disk and does not render an empty placeholder as if it were source.
