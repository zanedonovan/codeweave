## ADDED Requirements

### Requirement: Verified immutable compiler dependency reuse

The whole-body qualification runner MUST obtain only the eleven exact manifest-pinned Scala compiler JARs, through a dependency-only main-branch cache or the existing fixed official Maven sources.

#### Scenario: An exact dependency cache is available
- **WHEN** a whole-body job restores the exact OS and compiler-manifest cache key
- **THEN** it MUST validate the complete regular single-link bounded inventory and every SHA-256, copy it into a fresh verified job-local compiler directory and run all current-candidate compiler and evidence qualification normally.

#### Scenario: The exact dependency cache is absent
- **WHEN** no cache material is restored
- **THEN** the job MAY fetch the fixed official HTTPS artifacts with bounded transient retries and MUST publish only a complete verified fresh inventory.

#### Scenario: Dependency material is partial, unsafe or substituted
- **WHEN** a cache or fetched input is missing, extra, linked, nonregular, oversized, malformed, redirected or digest-mismatched, or a cache validation fails
- **THEN** no partially prepared output or cached evidence may qualify, and an invalid cache MUST NOT be silently replaced by a download.

#### Scenario: The input inventory or destination changes during preparation
- **WHEN** a held input directory or earlier-read child changes, or a destination name appears before Linux publication
- **THEN** the helper MUST refuse the detected input substitution and MUST atomically refuse replacement of the raced destination without publishing a partial inventory.

#### Scenario: The trusted seed is requested
- **WHEN** the default-branch dependency seed workflow runs on main
- **THEN** only the exact fully verified dependency directory may be saved under its exact key. QA consumers MUST NOT write that cache or reuse any compiler outcomes, producer, test, provenance or parity decisions.
