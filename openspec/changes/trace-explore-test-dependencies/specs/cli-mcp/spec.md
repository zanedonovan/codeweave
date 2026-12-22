## ADDED Requirements

### Requirement: Explore carries bounded evidence for code and test callers

For retained callable search results, explore SHALL identify direct callers and test-like files reached through at most three same-repository materialized static call edges. Evidence MUST identify the exact nodes and sites from the same indexed revision and MUST NOT claim execution, coverage or absence of all tests.

#### Scenario: An indexed test calls through a production helper
- **WHEN** a test-file function calls a helper that calls the requested symbol
- **THEN** the result exposes the directed two-hop call witness as locations, without fetching or inserting the callers' source bodies into the impact section

#### Scenario: An alias, a non-call reference or a matching filename supplies no call
- **WHEN** no incoming indexed call connects the search root to that candidate
- **THEN** the candidate is not reported as evidence and a root with no observed callers has no dependent entry

#### Scenario: A bounded traversal or its output is truncated
- **WHEN** the traversal or rendering reaches a configured limit
- **THEN** it marks the result incomplete, keeps the full explore result within its advertised byte budget and does not report an unqualified absence of test evidence
