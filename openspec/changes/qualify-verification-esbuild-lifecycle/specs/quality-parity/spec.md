## ADDED Requirements
### Requirement: Authenticate optional comparative test helper shutdown
A comparative verifier MAY use an explicit pinned helper-lifecycle runner. It MUST preserve original test inputs, assertion selection, CLI arguments and actual result status, and reject any unverified helper or external process ownership.
#### Scenario: Exact helper closes after ordinary test shutdown
- **WHEN** an authenticated Vitest run uses the admitted esbuild service
- **THEN** the optional runner MUST require actual same-parent exit and close evidence and unchanged process status before accepting an independently guarded result.
#### Scenario: Missing evidence or unrelated adoption
- **WHEN** the runtime pin, lifecycle receipt, direct parent or process drain is uncertain, or an unexpected child was adopted
- **THEN** the optional runner MUST refuse qualification, even when the reporter or child exit is successful.
#### Scenario: Fresh harness identity
- **WHEN** the verification runner source changes
- **THEN** historical receipt identities MUST remain unchanged; current comparison claims MUST use actual fresh evidence for the new harness.
