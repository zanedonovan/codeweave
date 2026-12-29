## ADDED Requirements

### Requirement: Explicit compatibility custom affected-test filter

For the existing explicit bound-checkout affected CLI only, a nonempty custom filter SHALL classify indexed paths using the bounded ordinary pinned upstream wildcard conversion and unanchored matching. Empty or absent filters SHALL preserve the existing default test-name classification. Default native/archive/API glob matching, scope checks, BFS, and revision envelope MUST remain unchanged; classification MUST NOT grant any filesystem or new repository access.

#### Scenario: Nested test files match the original documented filter
- **WHEN** a published repository has reachable root and nested package tests and the operator invokes the explicit bound-checkout affected CLI with --filter 'e2e/*.spec.ts'
- **THEN** the matcher includes the original unanchored single-star matches including nested packages, while the single star cannot span a slash and unreachable indexed paths are not returned.

#### Scenario: Original substring behavior is confined to the compatibility profile
- **WHEN** a filter matches an embedded directory substring or a filename prefix of a reachable path
- **THEN** the explicit local profile follows the documented pinned upstream matching behavior, while native/archive queries retain their existing matcher and no extra source or repository authority is granted.

#### Scenario: Invalid filters and checkout scopes fail closed
- **WHEN** an invalid or over-budget compatibility filter is supplied, or a request uses a foreign or unbound checkout or invalid changed path
- **THEN** the CLI refuses the operation rather than silently falling back to default classification or revealing other indexed or checkout content.
