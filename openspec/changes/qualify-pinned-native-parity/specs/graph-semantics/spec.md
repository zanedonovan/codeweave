## ADDED Requirements
### Requirement: Independently observed native extraction parity
The verifier SHALL distinguish a genuine independently built native reference, its WASM fallback, the Rust source API, and the published graph.

#### Scenario: Missing or unusable upstream addon
- **WHEN** the pinned addon cannot be verified or loaded
- **THEN** the conditional reference bodies MUST be reported as unavailable, without counting skipped assertions or substituting another implementation.

#### Scenario: Real source facts and malformed input
- **WHEN** the original and Rust implementations inspect the same fixture or transformed CRLF input
- **THEN** compare actual nodes, edges and unresolved references at their observed positions; record malformed-source behavior and any fallback separately.

#### Scenario: Incremental evidence
- **WHEN** a scoped declaration, comment, or reference changes in an admitted project
- **THEN** a warm published index and a fresh index must agree; a failed parse must not silently replace a valid earlier graph.

#### Scenario: Explicit extracting origin and an unambiguous dereference site
- **WHEN** a Ruby or PHP producer explicitly marks a reference with the extraction-origin flag, or a C++ member dereference call has a byte-aligned complete-tree recovery certificate
- **THEN** preserve that source's own file path only for the marked reference, and the original explicit operator reference at its source range; do not infer a foreign target, execute an operator, accept unrelated syntax errors or inject file origins into ordinary calls.
