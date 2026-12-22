## ADDED Requirements

### Requirement: Replay exact original corpus-selection behavior predicates
The compatibility verifier MUST run byte-identical selected upstream Vitest files and their unchanged assertions in independent reference and native lanes. It SHALL retain per-case outcomes, original revision/file hashes, native binary hash and adapter hash.

#### Scenario: Exercise all selected assertions on the actual native product
- **WHEN** a maintainer runs the portable-bodies verification against the pinned source and a specified CLI
- **THEN** exactly 14 matching original bodies are evaluated in each lane: seven include, four exclude, two extension-indexing and one Android-resource case
- **AND** file membership and symbol observations in the native lane derive from a real CLI-indexed graph, never a fixture-name table or calls to the reference scanner.

#### Scenario: A predicate fails or the harness cannot collect the requested bodies
- **WHEN** any selected expectation fails
- **THEN** the report identifies its actual lane, complete test title and failed assertion, and strict acceptance fails
- **AND** missing test bodies, a build failure, or the absence of a report cannot be counted as a pass.
