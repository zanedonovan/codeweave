## ADDED Requirements

### Requirement: Bounded local static flow evidence
Ordinary explore SHALL optionally return a source-located local static call path only when two distinct explicit callable names identify unique retained definitions and a complete bounded walk of the materialized positively certified ordinary JS/TS function-call graph finds one shortest path of two or three hops. It SHALL NOT infer runtime order, virtual dispatch, synthesized or event dispatch, cross-repository flow or ambiguity resolution.

#### Scenario: Unique observed local chain
- **WHEN** a query names both endpoints of a uniquely identified, fully inspected local declared call chain with real source coordinates, current published qualification metadata and exact AST bare callee identity (not a normalized member name)
- **THEN** the response may cite the static path and exact per-hop source coordinates, without reading checkout source or claiming execution.

#### Scenario: Ambiguous or incomplete evidence
- **WHEN** a name or shortest path is ambiguous, an intervening endpoint is not retained, source-site coordinates or current positive direct certificate are missing, or a traversal cap is hit
- **THEN** the response omits the optional witness and leaves existing ranked evidence intact.

### Requirement: Consistent bounded presentation
The typed graph witness SHALL retain existing response and privacy limits, and Markdown SHALL render only its exact retained repository, definition identities and source locations.

#### Scenario: Result pruning
- **WHEN** any needed identity is removed or the output budget would be exceeded
- **THEN** omit the entire optional witness without orphaned links or a fabricated alternate path.
