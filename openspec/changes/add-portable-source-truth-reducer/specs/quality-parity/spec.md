## ADDED Requirements

### Requirement: Portable supplementary source-qualified v2 receipt reduction

The QA utility SHALL reduce independently authenticated same-subject actual evidence using typed interface and event source adjudication while retaining the complete legacy decision and raw reference metrics.

#### Scenario: Exact independently supplied actual evidence
- **WHEN** the trusted manifest digest, source, build, child-process, compiler, graph and public observation evidence all validate and every unaffected original source rule remains enforced
- **THEN** the utility MAY report a separate supplementary v2 local diagnostic disposition, with zero raw parity credit and release qualification false.

#### Scenario: Incomplete or untrusted evidence
- **WHEN** a manifest or receipt is substituted, stale, unbound to its subject, missing a source/domain/control, or contains an unqualified extra relation
- **THEN** the utility SHALL fail closed without rewriting legacy measurements or granting release authority.
