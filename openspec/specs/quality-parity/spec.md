# Quality and parity acceptance

## Purpose
Define how to decide whether a candidate reproduces required behavior, without mistaking a green unit test, matching count or corrected reference defect for overall parity.

## Requirements

### Requirement: Distinct literal and source-truth evidence
A parity report SHALL retain exact upstream natural endpoints, edge kinds, input digests and binary identity. A literal difference MUST remain visible even if a separate source adjudication proves the reference conclusion wrong. An unreviewed difference, unsupported alternative, or genuine missing navigation SHALL fail semantic acceptance.

#### Scenario: Changed fixture or new omission
- **WHEN** a previously adjudicated fixture changes, or an extra edge is missing in its project
- **THEN** an existing source exception cannot cover the new observation.

### Requirement: Artifact-bound end-to-end gates
A release candidate SHALL be tested through its actual packaged executable, with pinned upstream and public inputs. Required cases include clean CLI/MCP reads, edited incremental sync versus a fresh index, and both full/scoped public graph checks with a real dependent test. The explicit local CLI profile is assessed independently from intentionally different native JSON.

#### Scenario: Unit tests pass but the real dependent test is missing
- **WHEN** the candidate fails to return the required source-confirmed Rust integration test in either public scope
- **THEN** the public E2E gate remains red.

### Requirement: Measurement is not completion
A stable candidate MUST achieve the configured 100% measured workspace line and branch gates, pass the selected mutation gates and read-only review, and retain denominator and unchanged/failed results. A specification that passes schema validation is not evidence that these goals have been reached.

#### Scenario: Incomplete or stale evidence
- **WHEN** a relevant workspace module has unmeasured executable code, a selected fault survives, or receipts refer to another binary
- **THEN** complete coverage and release acceptance MUST NOT be claimed.
