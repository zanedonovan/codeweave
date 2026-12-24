## ADDED Requirements

### Requirement: Explicit indexed Markdown navigation
The CLI and MCP server SHALL support an explicitly selected indexed node/explore Markdown response without changing default typed JSON, read authority, tool grants or source retention. The presentation SHALL contain only held, returned indexed evidence, preserve relevant snapshot citations, and bound complete UTF-8 output.

#### Scenario: Explicit Read-like file window
- **WHEN** an operator selects Markdown and requests a file with a line window
- **THEN** it displays actual numbered retained lines, truthful pagination/dependency limits or absence or withheld disposition, with no checkout fallback.

#### Scenario: Ambiguous definition and typed relation
- **WHEN** multiple definitions or qualified static edges occur in returned evidence
- **THEN** Markdown distinguishes identities/locations and actual qualified relations, without fabricating calls or runtime proof.

#### Scenario: Budget and source opt-out
- **WHEN** output would exceed the render ceiling or source is not retained/withheld
- **THEN** complete lower-priority source sections and orphan relations are omitted with an honest bounded notice, counts and citations describe what is displayed, and no new source is read.

#### Scenario: Default and explicit transports
- **WHEN** default and explicitly configured stdio, HTTP or CLI profiles read one indexed snapshot
- **THEN** default JSON is unchanged, explicit text is real product output, and transport authorization/metadata/no-write behavior remains unchanged.
