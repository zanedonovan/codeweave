## ADDED Requirements

### Requirement: Explicit module and declaration lookup

The indexer MUST restrict newly supported module and type navigation to source-backed relationships within the selected checkout. A supplied catalog lookup MUST NOT be described as a compiler or project resolution.

#### Scenario: Explicit module path
- **WHEN** a supported Python, Rust or C++ source unambiguously declares a dependency or target within its source scope
- **THEN** the graph may reference the exact indexed target at that source site and does not substitute a same-named decoy.

#### Scenario: Unproven runtime or framework
- **WHEN** a dependency, import root, macro, conditional or declaration context cannot be established
- **THEN** the graph does not claim the call or registration executed.

#### Scenario: Invalidation
- **WHEN** the admitted source target disappears, becomes ambiguous or belongs to compiler evidence
- **THEN** heuristic edges retract without overriding compiler ownership, including on warm sync.

#### Scenario: Isolated lookups
- **WHEN** a consumer asks for a candidate from an explicit logical file or JVM declaration inventory
- **THEN** the result describes only that inventory and applicable real production lookup rules; absent native APIs are reported as unpaired rather than imitated.
