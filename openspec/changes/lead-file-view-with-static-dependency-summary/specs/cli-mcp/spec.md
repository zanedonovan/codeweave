## ADDED Requirements

### Requirement: Bounded leading static file dependency summary

An explicitly selected indexed node file-view Markdown response SHALL place a bounded static dependency summary before displayed source using only held local paths and complete or incomplete count evidence. One complete bounded dependent path MAY appear inline once; other displayed paths SHALL remain escaped and whole. Source authority, fences, source priority, output ceiling, typed JSON and default modes SHALL remain unchanged.

#### Scenario: Complete singleton dependent
- **WHEN** exactly one distinct dependent path is returned with explicit complete evidence and the whole safely rendered path fits the bounded summary
- **THEN** the summary leads the source with the static count and the path inline, without a duplicate dependency row.

#### Scenario: Incomplete or unrenderable paths
- **WHEN** the returned dependent list is incomplete or whole dependency rows cannot all fit the render ceiling
- **THEN** the leading static summary truthfully qualifies the displayed count, each displayed path appears in a whole safely escaped row or bounded safe inline form, and omitted dependencies are not described as an exact complete inventory.

#### Scenario: Unchanged source and default response
- **WHEN** retained, absent, withheld, symbols-only or past-end indexed file views are requested through the CLI or official MCP server
- **THEN** the leading static dependency summary does not change source eligibility, numbered fences, source-window priority, snapshot citation, typed JSON or the default response format.
