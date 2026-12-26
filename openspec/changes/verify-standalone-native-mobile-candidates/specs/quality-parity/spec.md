## ADDED Requirements

### Requirement: Standalone mobile source candidate evidence

Verification SHALL exercise the public source-only Fabric and Expo inspector independently of project registration, preserve exact candidate metadata, identities and UTF-16 spans, and require no derived project references. Conflicting or unsupported property/module authority SHALL abstain according to the existing bounded syntax profiles.

#### Scenario: Explicit syntax candidate profile
- **WHEN** a supported authored fragment declares an exact component/property or module method
- **THEN** the direct public inspector returns only the expected syntax candidates at exact source sites and no project references

#### Scenario: Ambiguous authority and invalid input
- **WHEN** competing interfaces, duplicate declarations, unsupported type arguments or invalid public input are supplied
- **THEN** existing unsupported property/module inference and input limits remain enforced without changing direct admitted candidates or inventing registration

#### Scenario: Selected authority mutation
- **WHEN** the verifier temporarily removes the exact duplicate-interface veto
- **THEN** the focused independent property abstention test fails and pristine restoration passes
