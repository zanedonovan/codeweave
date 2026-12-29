## ADDED Requirements
### Requirement: Guarded Explore test context selection
Ordinary Explore SHALL omit incidental test source groups from non-test context only when at least two distinct eligible non-test file groups are available, without removing test caller evidence for retained roots.

#### Scenario: Checkout flow with test source decoy
- **WHEN** a query about a flow matches two implementation files and a test file
- **THEN** the implementation groups occupy the source/file budget and the test file remains discoverable in blast-radius witnesses

#### Scenario: Explicit test request or insufficient implementation groups
- **WHEN** a query explicitly requests a test, exact test symbol or test file, structured name/path filters, or fewer than two implementation groups are available
- **THEN** retain the test group as a candidate

#### Scenario: Paired output evidence
- **WHEN** comparing original Markdown and native output
- **THEN** record ordered file groups and match a source marker only inside its owning expected file, preserving former metrics separately
