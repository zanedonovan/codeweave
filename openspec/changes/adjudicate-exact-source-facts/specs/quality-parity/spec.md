## ADDED Requirements

### Requirement: Individually reproduced semantic substitutions
The release verifier SHALL allow only individually pinned source-supported corrections, tested on the actual candidate against both positive and negative controls. It MUST NOT subtract a count or accept a previously unseen natural endpoint by matching a domain, method name or reason code.

#### Scenario: Another edge disappears in the same fixture
- **WHEN** a corrected fixture demonstrates one reviewed substitution but a previously matched unrelated relationship disappears
- **THEN** the additional missing relationship remains a release failure.

#### Scenario: The claimed replacement cannot be navigated
- **WHEN** the verifier cannot establish the required exact graph and public navigation controls on the candidate
- **THEN** the substitution does not pass, even if the incorrect reference call is absent.

#### Scenario: An SDK-shaped token is present without its declaration or registration
- **WHEN** a specifically pinned unbound macro/DSL spelling exists in the source but the reference invents a declared method and direct call
- **THEN** the release verifier MUST verify the exact source spelling and missing declaration, independently navigate a corrected fixture with an explicit binding, and reject any unrelated missing endpoint.

#### Scenario: A logical relationship is not an ordinary direct call
- **WHEN** a JSX element or registered native event is a source-backed navigation target
- **THEN** the verifier MUST observe the precise typed relationship in the graph and through the public CLI and MUST reject the same inferred link on a binding-removal control.
