## ADDED Requirements
### Requirement: Read a bounded repository graph without source disclosure
The read model SHALL inspect one pinned repo revision, expose only approved fields, and reject unsafe archive identities or reads above fixed budgets before presenting them as complete.
#### Scenario: Positive and negative scope
- **WHEN** a caller opens a native graph while another writer publishes a new revision or a second repo reuses the same node ID
- **THEN** it observes the pinned repo only, without foreign edges, retained source, docstrings, or arbitrary metadata.
#### Scenario: Incomplete evidence
- **WHEN** extraction emitted partial diagnostics, evidence is malformed, or the graph exceeds the read budget
- **THEN** missing information MUST NOT be reported as proof of absence.
### Requirement: Inspect containment and file dependency evidence
The graph SHALL report direction-correct local relationships, cycle witnesses and node statistics from the recorded edges, with an explicit conservative scope for unreferenced candidates.
#### Scenario: Symbol to same or different file
- **WHEN** a file contains a same-file relation, a non-containment edge to another file and a reverse edge
- **THEN** direct dependencies exclude the file itself, dependents use the opposite direction, and a reported cycle follows actual file edges.
#### Scenario: Candidates and metrics
- **WHEN** distinct call sites reference a private symbol while an exported or unknown-export symbol has no incoming call
- **THEN** metrics count each recorded site and neither a referenced symbol nor an exported or unknown-export symbol is reported as an unreferenced candidate.
#### Scenario: Ambiguous containment
- **WHEN** a node has multiple different parents or a cyclic parent chain
- **THEN** the query signals the anomaly rather than inventing a unique containment depth.
