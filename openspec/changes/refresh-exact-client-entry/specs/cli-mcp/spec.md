## ADDED Requirements

### Requirement: Refresh only changes an explicitly identified managed launch command

The local CLI SHALL offer a dry-run-first refresh of one explicitly selected client config when the complete prior managed entry matches the exact supplied old executable and current DB/repo/stdio args. It MUST NOT execute either launcher, create a missing install, alter approvals/instructions or rewrite a differently configured server.

#### Scenario: An installed client points at a moved binary
- **WHEN** the operator selects an existing fully matching old entry and separately requests apply
- **THEN** only that entry changes to the current executable; siblings survive, and repeating the operation reports unchanged

#### Scenario: The target is missing, stale in a different way, or has extra fields
- **WHEN** no matching old/current descriptor exists
- **THEN** an absent installation is reported without creating it, and ambiguous or conflicting ownership is refused without modifying user data

#### Scenario: Config preservation and authority are independently verified
- **WHEN** a managed TOML block neighbours other tables or contains a multiline string with header-like contents
- **THEN** only its actual parsed table/value is eligible for editing, and a symlink, conflicting path or replaced target cannot silently grant access to another file
