## ADDED Requirements
### Requirement: Indexed declaration of an explicitly imported Java receiver
The graph MUST navigate an eligible explicit nominal field call only to a compatible member on the exact imported type and MUST NOT label it an observed runtime implementation.
#### Scenario: Neighboring alternate class
- **WHEN** a caller imports the service package class, declares a field of that class and invokes a uniquely compatible public string-argument method
- **THEN** incoming and outgoing navigation show the service declaration rather than a neighboring DAO declaration, regardless of whether the field is initialized
#### Scenario: Unproven or changed source binding
- **WHEN** scope, visibility, receiver identity, parameter signature, distinct target or compiler authority is in doubt
- **THEN** the inferred relationship is absent and a later sync retracts any stale destination
