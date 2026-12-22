## ADDED Requirements

### Requirement: Replay unchanged source-local predicates through the native library
The verifier SHALL execute all declared original Vitest bodies in both lanes, with every expected title and suite hash bound to the pinned source. It MUST report scoped Rust library results separately from CLI/publication and end-to-end resolution.

#### Scenario: An original test asks for nodes or references extracted from source
- **WHEN** the selected body supplies file path, source and any explicitly supported language
- **THEN** the native lane calls the actual native detector/extractor and exposes its rows, identities, coordinates and references, without manufacturing expected members.
- **AND** the receipt binds the tested helper image and adapter, upstream source files and each lane outcome.

#### Scenario: A case or test-runner operation fails
- **WHEN** there is a legitimate difference in an original predicate
- **THEN** retain that failed predicate and its lane in the measured denominator; strict acceptance does not pass.
- **AND** unexpected skipped/missing bodies, unrelated worker failures, or unsupported adapter calls cannot masquerade as an assertion match.
