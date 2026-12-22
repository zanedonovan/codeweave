## ADDED Requirements

### Requirement: Individually reproduced semantic substitutions
The release verifier SHALL allow only individually pinned source-supported corrections, tested on the actual candidate against both positive and negative controls. It MUST NOT subtract a count or accept a previously unseen natural endpoint by matching a domain, method name or reason code.

#### Scenario: Another edge disappears in the same fixture
- **WHEN** a corrected fixture demonstrates one reviewed substitution but a previously matched unrelated relationship disappears
- **THEN** the additional missing relationship remains a release failure.

#### Scenario: The claimed replacement cannot be navigated
- **WHEN** the verifier cannot establish the required exact graph and public navigation controls on the candidate
- **THEN** the substitution does not pass, even if the incorrect reference call is absent.
