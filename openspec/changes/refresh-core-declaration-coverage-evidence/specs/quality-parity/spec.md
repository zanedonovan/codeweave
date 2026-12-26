## ADDED Requirements

### Requirement: Core module-root declaration evidence after verified navigation

The coverage verifier MUST allow absence of local counters only for the exact reviewed declaration-only core module root, with the verified navigation implementation independently included in the existing production counter inventory. It MUST NOT credit absent counters, accept changed declaration bytes, exempt the implementation, or weaken coverage and release thresholds.

#### Scenario: New module declaration with separate executable implementation

- **WHEN** the current exact reviewed module root has no local counters
- **THEN** classify only that exact file as declaration-only, and refuse qualification if the separately tracked executable implementation is missing counters even when the file inventory is otherwise complete.
