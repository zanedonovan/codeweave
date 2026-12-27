## ADDED Requirements

### Requirement: Real-source raw extraction oracle
A TypeScript oracle SHALL bind exact source paths and bytes to an independently recorded pinned original JS/WASM result with the native addon disabled. The candidate MUST use raw extraction under those paths and compare complete node, edge and unresolved-reference multisets with established row normalization. It MUST NOT rewrite expected facts from candidate output or grant hosted literal-declaration or measured coverage credit.

#### Scenario: An actual real-source comparison differs
- **WHEN** parsing fails or one of the source's node, edge or unresolved-reference count/digest pairs differs from the original
- **THEN** the case MUST retain the actual raw difference and fail the equality control, reporting the other groups when available and independent files without adding a source exception.

### Requirement: Duplicate-preserving compact oracle digest
The compact digest MUST preserve every duplicate record, UTF-8 byte sorting, recursive object-key canonicalization, ordered array elements, exact record framing and independent counts.

#### Scenario: Duplicate facts or different key order
- **WHEN** an all-field row occurs more than once, or object keys are presented in a different insertion order
- **THEN** the digest MUST retain every occurrence, sort object keys recursively by UTF-8 bytes and preserve ordered array elements and exact record count.
