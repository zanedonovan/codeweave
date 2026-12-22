## ADDED Requirements

### Requirement: Navigate a bounded declared local graph without inventing evidence

Graph traversal SHALL operate on one admitted source-free indexed revision, preserve edge directions and distinct source occurrences, and return no vertices not present in the graph. Result bounds, partiality and unknown identities MUST be explicit.

#### Scenario: Branching, multiple occurrences, and vertex cap

- **WHEN** a node has both calls and references to its neighbor, multiple source lines, and a high fan-out
- **THEN** a complete walk SHALL preserve distinct occurrences and return each reached vertex once. A capped walk SHALL never exceed its root-inclusive vertex limit or invent, reverse or dangle an edge.

#### Scenario: Directed shortest and type paths

- **WHEN** a direct path and a longer detour exist, an unrelated direction has no path, and sibling types share a base
- **THEN** a directed shortest-path result SHALL distinguish missing or unreachable endpoints from the zero-edge self path. Type hierarchy SHALL follow only true extends/implements ancestors and descendants of the selected type, without ascending from descendants into siblings or including unrelated calls.

#### Scenario: Four-file source corpus and fixed graph predicates

- **WHEN** the pinned whole graph suite is replayed
- **THEN** all 32 title/line identities and 62 static assertion sites SHALL be retained, distinguishing fixture construction from result computation. Nonexecuted assertions, unsupported cases, scope limits and independent semantic controls MUST NOT be counted as extra whole-body passes.
