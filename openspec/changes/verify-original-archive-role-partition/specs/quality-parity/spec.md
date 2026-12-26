## ADDED Requirements

### Requirement: Independent archive role partition regression
The full-local parity preflight MUST verify that all seven collector roles partition the complete profile registry, with the optional synthesis archive role separate from the established archive role. It MUST check actual ordered invocations outside collector exception handling and preserve earlier accepted rows through rejected and later successful shards.

#### Scenario: An optional archive role is accidentally included in the old archive pass
- **WHEN** the default archive collector attempts a synthesis profile
- **THEN** the independent role regression MUST fail even if the collector catches an exception from that lane, without changing the mandatory gate, selected declaration identities or raw outcomes.

#### Scenario: Each role rejects some observations
- **WHEN** a transport refusal or qualification refusal occurs before or after a qualifying observation
- **THEN** each checkpoint MUST preserve every earlier accepted identity and raw verdict, admitting only qualifying subsequent observations, and no role MUST invoke another role's profile.
