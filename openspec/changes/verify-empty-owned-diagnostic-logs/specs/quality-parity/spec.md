## ADDED Requirements

### Requirement: Owned diagnostic output stream custody
The optional interface diagnostic MUST accept genuine empty stdout or stderr logs from an owned completed command, only within the existing byte and aggregate bounds and with exact held regular-file identity, observed size, digest and independent exit/ownership verification. All archive, executable, metadata and input readers MUST keep their strict positive-size contract.

#### Scenario: An owned command produces no stderr or stdout
- **WHEN** a real command emits one or both empty output streams and exits successfully with verified ownership and drain
- **THEN** the diagnostic records zero bytes and the empty SHA-256 for each empty stream, preserving any actual nonempty output, without substituting semantic evidence.

#### Scenario: Empty or changed semantic evidence and unsafe files
- **WHEN** the CLI or SDK omits valid JSON, a process exits unsuccessfully, or a held log changes size/identity or is not a canonical single-link regular file
- **THEN** the diagnostic refuses qualification and keeps the separate raw/source-truth gates unchanged.
