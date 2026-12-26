## ADDED Requirements

### Requirement: Held direct SwiftPM final-class wrapper navigation
Source-derived final-class wrapper navigation MUST require a literal admitted root manifest, exact same-target direct declarations and held source authority; it MUST NOT expand the legacy pure-struct profile into a compiler or runtime claim.

#### Scenario: Explicit wrapper or metatype relation
- **WHEN** a plain final class in a supported direct SwiftPM target has an exact raw wrapper observation, or a supported nongeneric consumer references a uniquely declared same-target final-class metatype through the existing wrapper shape
- **THEN** the graph MUST publish only the supported references with their exact source and declaration identity and UTF-16 position, preserve raw extraction, and identify the additional held source authority without claiming runtime execution.

#### Scenario: Absent, ambiguous or compiler-owned authority
- **WHEN** the admitted manifest or direct target inventory is missing, ambiguous, omitted, unsafe, unsupported, or conflicts with held evidence or compiler-owned inputs
- **THEN** the additional class profile MUST abstain rather than read an omitted competitor or guess a declaration. Generic wrapper declarations MAY supply providers, but their own uses MUST NOT be admitted to the additional class profile.

#### Scenario: Incremental authority change
- **WHEN** an ignored competing target member changes only the direct inventory or eligible evidence is removed and restored
- **THEN** the affected class references MUST retract or restore atomically, fresh and warm graph results MUST agree, and unchanged sync MUST be a no-op.

#### Scenario: Verification scope
- **WHEN** authored fixtures or compiler controls demonstrate the additional source profile
- **THEN** their outcomes MUST remain separate from any unchanged-original parity result and MUST NOT constitute a runtime verification claim.
