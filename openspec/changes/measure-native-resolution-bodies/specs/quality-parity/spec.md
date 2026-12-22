## ADDED Requirements

### Requirement: Replay complete original resolution suites through real native outputs

A resolution-body compatibility claim MUST name each executed unchanged upstream body and both outcomes. It MUST NOT translate original assertions into bespoke expectations, infer source relationships in the adapter, suppress unexpected calls, or silently count an unsupported operation as a passing negative.

#### Scenario: An unchanged factory-call body has a same-name decoy

- **WHEN** the original Rust/Go factory describe blocks run against original and port lanes
- **THEN** each fixture body, declarations and expectations are unmodified and the port derives the asserted incoming edges from its actual persisted graph; the artifact identifies successful and failed assertions separately.

#### Scenario: Native transport cannot serve an invoked API

- **WHEN** a selected body invokes an operation that cannot be represented faithfully
- **THEN** the harness reports it as unverified/unsupported or fails the measurement; it does not fabricate a neutral value or omit the body.
