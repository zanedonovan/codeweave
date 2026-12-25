## ADDED Requirements
### Requirement: Internal Zustand action replacement regression evidence
Verification MUST independently exercise the existing source-authority predicate that refuses literal internal setter updates to an action key.
#### Scenario: Literal ordinary state update and action replacement
- **WHEN** a recognized typed store's stable initializer getter and exported consumers have exact natural calls and its internal setter updates only an ordinary state field
- **THEN** all three expected declared-action links are visible at the raw call coordinates.
- **WHEN** only the setter's literal key is changed to replace an existing action with a type-compatible callable
- **THEN** the same raw call observations remain and all three links are withheld without any arbitrary fallback to same-name declarations; a fresh index agrees with the warm result, exact restore recovers the prior revision and a subsequent sync does not publish.
#### Scenario: Compiled predicate mutation
- **WHEN** only the existing action-key membership veto is removed and the dedicated regression is compiled and executed
- **THEN** the negative control MUST fail; the pristine source and passing result are restored. This evidence MUST NOT imply new product behavior, runtime qualification or an unchanged original parity gain.
