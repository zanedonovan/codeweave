## ADDED Requirements

### Requirement: Ground factory receiver navigation in declared values

A derived receiver relationship MUST use source-backed and unambiguous factory value/return evidence in the supported source scope. A globally unique method spelling alone is insufficient proof. Unsupported shapes MUST abstain and uncertainty MUST NOT override compiler evidence.

#### Scenario: A local Go factory expression has a known concrete result

- **WHEN** a supported and stable source declaration identifies a single returned project type and a unique matching method
- **THEN** native navigation identifies the method belonging to that type, not a homonymous method on a decoy type.

#### Scenario: An invalid multi-result call chain or overwritten factory has a method-name match

- **WHEN** the return cannot support a direct call under the source language or a write makes the original factory value uncertain
- **THEN** no unverified direct call is materialized; the original body discrepancy is reported separately.

### Requirement: Preserve local inherited Nix binding identity

A Nix application to a value introduced by a directly visible local inherit-from binding MUST navigate to that exact local declaration, not a homonymous symbol in another file. The result MUST NOT claim an evaluated runtime function target.

#### Scenario: An inherited mkOption value is applied in the same let scope

- **WHEN** a parsed bare-name application in a let expression has one visible local inherit-from binding at an indexed declaration site
- **THEN** the application links to that declaration, while a parameter shadow, uncorroborated with-scope, dynamic binding or other file does not create such a link.
