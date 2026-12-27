## ADDED Requirements

### Requirement: Static Explore interface family Markdown

Ordinary Explore Markdown SHALL render the existing qualified same-file interface declaration-family hint with its count, visible member samples and an explicit runtime-unverified caveat. The optional block MUST NOT displace selected source, structural witnesses or other prior output. JSON and source authorization remain unchanged.

#### Scenario: Qualified interface family
- **WHEN** the current Explore response contains a matching static family and its signature and samples remain visible
- **THEN** display the declared type count and bounded sample locations without claiming resolved runtime targets or signature compatibility.

#### Scenario: Absent, invalid, pruned or over-budget hint
- **WHEN** the optional family is absent, invalid, stale, not visible, or cannot fit the remaining Markdown response budget
- **THEN** omit it without modifying prior output, opening source or querying again.
