## ADDED Requirements

### Requirement: Report attributable file windows without fabricating source

Native file reads SHALL report selected path, indexed revision, one-based displayed bounds, total line count when source is available, and honest truncation. Missing, ambiguous, not-retained and withheld states MUST be distinguishable.

#### Scenario: Explicit page of a large indexed file

- **WHEN** a caller reads lines 1000 through 1002 of the original big.ts fixture
- **THEN** the exact numbered source SHALL be returned with the correct total including a final empty line. An offset past EOF SHALL return no source lines and an explicit past-end state.

#### Scenario: Withheld values, map or file miss

- **WHEN** a display-policy-protected YAML/properties file, a symbols-only request, or an ambiguous/missing file is queried
- **THEN** the normal reader MUST NOT return a source body merely because an indexed or local file exists. Deliberate raw retrieval is a separate capability.

### Requirement: Bind qualified symbols to declared owners

A qualified local lookup SHALL not fall back to unqualified same-name declarations. Multiple exact bare names SHALL remain distinguishable; a file hint MUST restrict the matching declaration.

#### Scenario: Declared module versus a decoy file

- **WHEN** a Cargo target declares configurator::stage_apply and stage_detect, each defining run, alongside an unregistered lookalike
- **THEN** stage_apply::run, crate::configurator::stage_apply::run and configurator/stage_apply/run SHALL identify only the declared stage_apply definition. An unknown qualifier or one not grounded in a declaration MUST NOT select the decoy.

#### Scenario: Dotted method versus free function

- **WHEN** Session.request and a free request both exist
- **THEN** the dotted lookup SHALL select the method and an unqualified lookup SHALL return both identities with explicit ambiguity, without inventing calls.
