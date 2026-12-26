## ADDED Requirements

### Requirement: Multiple Kotlin source-set declaration evidence verification

Verification of the existing Kotlin source-set profile MUST distinguish independent declared JVM and Android alternatives, common direct literal calls through explicit imports, and conservative source authority refusal. It MUST NOT infer an executed target or modify production, raw parity or coverage grouping.

#### Scenario: Explicit common source and two platform source sets

- **WHEN** authored common and independent JVM/Android definitions have matching supported signatures and a separate module contains ordinary same-name declarations
- **THEN** verify distinct source-set reference metadata and exact positive common caller raw sites, with no cross-module or runtime selection claim. Valid unrecognized literal-argument forms and shadowed aliases must not create this source-call certificate.

#### Scenario: Explicit visibility outside the current narrow source profile

- **WHEN** one valid actual function adds an explicit public modifier not recognized by the current one-modifier source profile
- **THEN** verify only that declaration certificate retracts, common caller evidence and raw facts remain unchanged, warm and fresh publication agree, and restoration/no-op preserve the exact original snapshot.
