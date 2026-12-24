## ADDED Requirements

### Requirement: Source-qualified ordinary R6 local method navigation

A possible R6 instance-member relation SHALL depend on an actual explicit source generator, a compatible public member declaration and a bounded source-local receiver proof, never a global same-named method or an unverified R runtime load.

#### Scenario: Explicit unchanged generator and member
- **WHEN** an indexed ordinary R source contains a unique exact R6::R6Class generator assignment, a compatible actual literal public method declaration, and a unique niladic local construction immediately followed by the direct receiver member call in the same source
- **AND** source identity, actual graph owner/range, relevant binding uniqueness and compiler authority agree
- **THEN** the graph MAY identify the exact member candidate at its observed source location with runtimeVerified false.

#### Scenario: Unproven source or runtime authority
- **WHEN** the generator/provider/list/operator is unknown, shadowed, duplicated, rebound or opaque; the selected member is private, active, missing, ambiguous or dynamic; or constructor, caller, receiver, source coordinates or compiler evidence do not agree
- **THEN** the graph MUST abstain from that proposed R6 relation.

#### Scenario: Persistence across change
- **WHEN** source, provider evidence or target declaration changes, disappears or returns
- **THEN** supported warm and fresh publication SHALL agree, preserve raw extraction and avoid stale heuristic edges. No new original-site denominator may hide prior unverified assertions.
