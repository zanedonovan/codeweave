## ADDED Requirements

### Requirement: Explicit grouped indexed traversal Markdown
When the operator selects Markdown, callers, callees and impact SHALL render each returned definition independently from held indexed traversal evidence. Default typed JSON, selected-file semantics, source retention, tool grants and read authority SHALL remain unchanged.

#### Scenario: Homonym groups
- **WHEN** a traversal returns multiple distinct definitions
- **THEN** each displayed group identifies its own root and indexed revision, lists only its related nodes and typed edges, and reports its own static count without claiming runtime effects.

#### Scenario: Selected-file miss and narrowed hit
- **WHEN** a file-qualified query returns no definition or one definition
- **THEN** the renderer displays the strict miss without broader fallback or one independent group without an ambiguous-count heading.

#### Scenario: Bounded evidence
- **WHEN** traversal evidence is incomplete or exceeds the renderer ceiling
- **THEN** the text labels partial counts, omits complete groups as needed, and does not fabricate edges, merge definitions, display withheld source or cut arbitrary Markdown bytes.

#### Scenario: Explicit transports
- **WHEN** callers, callees or impact are read via explicit CLI Markdown or MCP startup Markdown
- **THEN** text is generated from the same authorized held typed result and default JSON and non-navigation tools retain their prior output contracts.
