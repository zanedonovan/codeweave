## ADDED Requirements
### Requirement: Reference Node distribution identity
The Linux reference runtime replay SHALL accept only the reviewed official Node.js v24.24.0 Linux x64 executable under the exact version and SHA-256 pin.

#### Scenario: Official runtime selected by setup-node
- **WHEN** the installed executable matches the reviewed official distribution digest
- **THEN** the runtime identity check passes without bypassing the independent dependency, source and artifact checks

#### Scenario: Same version, different executable
- **WHEN** the executable digest differs from the exact reviewed pin
- **THEN** the runtime replay is rejected and retains the observed digest with no new parity or release credit
