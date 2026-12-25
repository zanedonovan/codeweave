## ADDED Requirements
### Requirement: Source-qualified C# implicit-local receiver in one explicit block namespace
The graph MUST navigate the bounded existing implicit-local receiver in a certified single block namespace only when the exact natural constructor and call observations agree with source and namespace/class/method ownership.
#### Scenario: Two-statement local construction and direct member call
- **WHEN** an eligible source method in the certified namespace first initializes a unique `var` local with a plain niladic same-file constructor and immediately invokes its unique accessible niladic member
- **THEN** the exact raw instantiation and call must share the source owner and the published typed call must carry the namespace basis and implicit-local receiver marker with runtime verification false.
#### Scenario: Missing constructor evidence and local authority
- **WHEN** the raw constructor is missing, duplicated, mismatched, compiler-owned or the implicit local/namespace/type authority becomes ambiguous, re-bound, inaccessible or unsupported
- **THEN** this profile MUST abstain without arbitrary same-name fallback and a fresh index must agree with the warm result. Existing global behavior and separate factory profile remain intact.
