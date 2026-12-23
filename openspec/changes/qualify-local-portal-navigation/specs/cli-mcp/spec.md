## ADDED Requirements

### Requirement: Bounded local portal navigation
The optional dashboard and explicit CLI graph mode SHALL expose scoped recorded incoming relations for exact declaration identities, preserving per-target groups, site evidence, bounds and qualification. Exact-ID expansion SHALL require the returned repository revision.

#### Scenario: Homonymous declarations
- **WHEN** a symbol name has distinct indexed declarations
- **THEN** each returned group identifies a different exact root, preserves only the observed sites to that root, and reports omitted roots or sites explicitly.

#### Scenario: Expansion, stale revision, or missing identity
- **WHEN** an operator expands an exact identifier from a returned revision
- **THEN** only that identifier in the selected repository is traversed, and a stale revision or missing identifier cannot substitute another name.

#### Scenario: Dashboard source access
- **WHEN** an authorized reader requests a viewer, prefix suggestion or graph projection
- **THEN** the existing snapshot and source-retention policy govern the reply, and unknown fields, malformed options and unauthorized requests cannot read arbitrary files or additional archives.

### Requirement: Historical heuristic qualification
A read-only historical graph without supplemental qualifier tables SHALL NOT assert heuristic direct-call witnesses in explore solely because a plausible site exists.

#### Scenario: One repository is republished
- **WHEN** an older physical archive lacks qualifiers and the current writer republishes only one repository
- **THEN** the untouched historical repository remains unqualified, and only the genuinely republished repository can return qualified witnesses.
