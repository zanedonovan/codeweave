## ADDED Requirements

### Requirement: Replay nested language and public graph bodies without erasing failures
The adapter MUST distinguish source-local extraction from graph integration, bind both lanes to original source bytes and complete declared test names, and preserve failed observations.

#### Scenario: An original nested test inspects language-specific source data
- **WHEN** the original case supplies a source string and checks its member, reference or diagnostic information
- **THEN** expose native extractor observations with explicit row-shape adaptation and retain each outcome, exact source line and full enclosing describe path.
- **AND** an unrecognized adapter operation or no executed assertion cannot succeed silently.

#### Scenario: An original graph case asks about callers, callees or impact
- **WHEN** a selected case indexes a fresh project and requests a graph traversal by declaration identity
- **THEN** the native result MUST come from a real CLI query on its published repository, not a reconstruction that calls the reference implementation.
- **AND** record this CLI integration outcome separately from parser-only results.
