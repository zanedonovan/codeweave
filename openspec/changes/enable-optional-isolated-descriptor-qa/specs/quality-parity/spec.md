## ADDED Requirements

### Requirement: Optional isolated descriptor lifecycle diagnostic

An optional hosted diagnostic SHALL accept only a verified exact-source Linux reference-QA archive and a separately pinned executable digest, use the existing bounded process supervisor, and require a verified fresh loopback-only namespace and capability drop before invoking the installed descriptor lifecycle verification.

#### Scenario: Explicit producer and artifact selection
- **WHEN** an explicit QA branch or manual dispatch selects a producer run, attempt, artifact ID and executable digest
- **THEN** the exact source, producer jobs, verified archive inventory and member identity must agree before the executable is considered

#### Scenario: Denied or unqualified isolation
- **WHEN** the runner cannot prove the distinct namespace, absence of nonlocal interfaces/routes, private loopback operation or capability drop
- **THEN** it refuses before daemon launch and records a failed diagnostic without a fallback

#### Scenario: Qualification scope
- **WHEN** the actual isolated lifecycle and owned drainage pass
- **THEN** evidence qualifies only the synthetic descriptor contract on the exact artifact; the optional route never changes release, operational-94, raw original or existing workflow qualification
