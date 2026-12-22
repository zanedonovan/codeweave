## ADDED Requirements

### Requirement: Ground factory receiver navigation in declared values

A derived receiver relationship MUST use source-backed and unambiguous factory value/return evidence in the supported source scope. A globally unique method spelling alone is insufficient proof. Unsupported shapes MUST abstain and uncertainty MUST NOT override compiler evidence.

#### Scenario: A local Go factory expression has a known concrete result

- **WHEN** a supported and stable source declaration identifies a single returned project type and a unique matching method
- **THEN** native navigation identifies the method belonging to that type, not a homonymous method on a decoy type.

#### Scenario: An invalid multi-result call chain or overwritten factory has a method-name match

- **WHEN** the return cannot support a direct call under the source language or a write makes the original factory value uncertain
- **THEN** no unverified direct call is materialized; the original body discrepancy is reported separately.
