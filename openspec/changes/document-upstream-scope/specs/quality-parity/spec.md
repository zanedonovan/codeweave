## ADDED Requirements

### Requirement: Separate portability planning from evidence of parity
The audit SHALL identify each original suite by path and source digest, and its declaration set by count and digest. Mixed provider/portable and host/policy-dependent suites SHALL remain open for per-case review. A planning classification MUST NOT exclude tests, alter measured pass counts, or qualify a release.

#### Scenario: An Omni suite contains locally observable behavior
- **WHEN** an Omni-backed fixture asserts retention, graph identity, or access boundaries that a SQLite client can observe
- **THEN** the audit SHALL keep those behaviors in scope and point to concrete original declaration sites.

#### Scenario: A classified suite or witness is substituted
- **WHEN** the original source, declaration identity, pinned revision or an allowed provider-only suite changes
- **THEN** verifying the recorded audit SHALL fail rather than applying a name-based fallback.
