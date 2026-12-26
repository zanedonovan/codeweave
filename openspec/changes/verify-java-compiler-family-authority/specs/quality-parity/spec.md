## ADDED Requirements

### Requirement: Ambiguous Java compiler method-family regression evidence
Verification MUST independently exercise existing complete-family authority for exact compiler definition, symbol-information and relationship evidence.

#### Scenario: Artifact-only ambiguity retracts only the affected family
- **WHEN** a source-valid interface and two implementations have two certified overloads and one independent method with uniquely anchored authored compiler-wire evidence
- **THEN** all six expected possible implementation candidates are present at exact source coordinates, with runtime verification false.
- **WHEN** only one implementation method in the overloaded family has a duplicate definition, duplicate symbol-information record, duplicate forward relationship or missing definition role
- **THEN** all four affected candidates are withheld, both unrelated candidates remain exact, no partial or arbitrary fallback appears, warm and fresh publication agree, exact restore recovers the prior revision and unchanged input does not publish.

#### Scenario: Compiled uniqueness-predicate mutation
- **WHEN** only the existing duplicate-definition authority veto (or independently the duplicate-symbol-information veto) is removed and the dedicated regression is compiled and executed
- **THEN** the negative control MUST fail; pristine source and passing result are restored. This evidence MUST NOT imply new product behavior, official compiler producer evidence, runtime qualification or an unchanged original parity gain.
